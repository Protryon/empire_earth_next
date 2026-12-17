//! Files and directories by game path, on std::fs. A game path is the game's Windows form in bytes (a volume or not,
//! either separator); [`native_path`] makes it the system's (POSIX: volumes and a case-insensitive lookup). The
//! Win32 behaviours the game relies on are kept on every system: a read-only file or a directory is not deleted,
//! a directory search is sorted as NTFS lists it and holds `.` and `..`, and a text-mode read turns CR LF into LF.
//!
//! Errors are `io::Error`s; [`error_code`] gives the Win32 code the engine records for one (`ESRecordNativeError`):
//! Windows' own, and on POSIX errno's twin or the code Win32 reports in the same case (a missing directory on the way
//! to a file is `ERROR_PATH_NOT_FOUND`, a missing file `ERROR_FILE_NOT_FOUND`).

use std::fs::{File, Metadata, OpenOptions};
use std::io::{self, BufReader, Cursor, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

pub use crate::plat_core::path::native_path;
use crate::plat_sys::text_mode::{filter_crlf, translate_mode};
#[cfg(unix)]
use crate::plat_sys::wildcard::{compare_no_case, wildcard_match};

/// Win32's file attribute bits, as [`attributes`] reports them.
pub const ATTR_READONLY: u32 = 0x01;
pub const ATTR_HIDDEN: u32 = 0x02;
pub const ATTR_DIRECTORY: u32 = 0x10;
pub const ATTR_ARCHIVE: u32 = 0x20;

/// The longest game path (Win32's `MAX_PATH`, its terminator included).
pub const MAX_PATH: usize = 260;

// ------------------------------------------------------------------------------------------- error codes

/// The Win32 error codes the file layer reports.
pub mod win32 {
    pub const FILE_NOT_FOUND: u32 = 2;
    pub const PATH_NOT_FOUND: u32 = 3;
    pub const TOO_MANY_OPEN_FILES: u32 = 4;
    pub const ACCESS_DENIED: u32 = 5;
    pub const INVALID_HANDLE: u32 = 6;
    pub const NOT_ENOUGH_MEMORY: u32 = 8;
    pub const NOT_SAME_DEVICE: u32 = 17;
    pub const WRITE_PROTECT: u32 = 19;
    pub const SHARING_VIOLATION: u32 = 32;
    pub const NOT_SUPPORTED: u32 = 50;
    pub const FILE_EXISTS: u32 = 80;
    pub const INVALID_PARAMETER: u32 = 87;
    pub const DISK_FULL: u32 = 112;
    pub const INVALID_NAME: u32 = 123;
    pub const NEGATIVE_SEEK: u32 = 131;
    pub const DIR_NOT_EMPTY: u32 = 145;
    pub const BUSY: u32 = 170;
    pub const ALREADY_EXISTS: u32 = 183;
    pub const FILENAME_EXCED_RANGE: u32 = 206;
    pub const DIRECTORY: u32 = 267;
    pub const FILE_INVALID: u32 = 1006;
    pub const TIMEOUT: u32 = 1460;
}

/// An error that carries the Win32 code it reports (an error std has no OS code for, or where Win32's differs).
#[derive(Debug)]
struct Win32Code(u32);

impl std::fmt::Display for Win32Code {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Win32 error {}", self.0)
    }
}

impl std::error::Error for Win32Code {}

/// An error of `kind` that reports the Win32 `code`.
pub fn coded_error(kind: io::ErrorKind, code: u32) -> io::Error {
    io::Error::new(kind, Win32Code(code))
}

/// The Win32 error code of an error, as the engine records it.
pub fn error_code(error: &io::Error) -> u32 {
    if let Some(Win32Code(code)) = error.get_ref().and_then(|e| e.downcast_ref::<Win32Code>()) {
        return *code;
    }
    if let Some(raw) = error.raw_os_error() {
        #[cfg(windows)]
        return raw as u32;
        #[cfg(unix)]
        return from_errno(raw);
    }
    match error.kind() {
        io::ErrorKind::NotFound => win32::FILE_NOT_FOUND,
        io::ErrorKind::PermissionDenied => win32::ACCESS_DENIED,
        io::ErrorKind::AlreadyExists => win32::ALREADY_EXISTS,
        io::ErrorKind::InvalidInput => win32::INVALID_PARAMETER,
        io::ErrorKind::OutOfMemory => win32::NOT_ENOUGH_MEMORY,
        // the "customer" bit: never a system code
        _ => 0x2000_0000,
    }
}

/// The Win32 code for an errno value; one without a Win32 twin is `0x20000000 | errno` (the "customer" bit).
#[cfg(unix)]
fn from_errno(errno: i32) -> u32 {
    #[rustfmt::skip]
    const TABLE: &[(i32, u32)] = &[
        (0, 0),
        (libc::ENOENT, win32::FILE_NOT_FOUND),
        (libc::ENOTDIR, win32::PATH_NOT_FOUND),
        (libc::EMFILE, win32::TOO_MANY_OPEN_FILES),
        (libc::ENFILE, win32::TOO_MANY_OPEN_FILES),
        (libc::EACCES, win32::ACCESS_DENIED),
        (libc::EPERM, win32::ACCESS_DENIED),
        (libc::EISDIR, win32::ACCESS_DENIED),
        (libc::EBADF, win32::INVALID_HANDLE),
        (libc::ENOMEM, win32::NOT_ENOUGH_MEMORY),
        (libc::EROFS, win32::WRITE_PROTECT),
        (libc::EXDEV, win32::NOT_SAME_DEVICE),
        (libc::EEXIST, win32::ALREADY_EXISTS),
        (libc::EINVAL, win32::INVALID_PARAMETER),
        (libc::ENOSPC, win32::DISK_FULL),
        (libc::ENOTEMPTY, win32::DIR_NOT_EMPTY),
        (libc::EBUSY, win32::BUSY),
        (libc::ENAMETOOLONG, win32::FILENAME_EXCED_RANGE),
        (libc::ETIMEDOUT, win32::TIMEOUT),
        (libc::ENOSYS, win32::NOT_SUPPORTED),
        (libc::ENOTSUP, win32::NOT_SUPPORTED),
    ];
    TABLE.iter().find(|(e, _)| *e == errno).map_or(0x2000_0000 | errno as u32, |(_, w)| *w)
}

/// errno of an error (POSIX), if it has one.
#[cfg(unix)]
fn errno_of(error: &io::Error) -> Option<i32> {
    error.raw_os_error()
}

/// A game path resolved; a failure reports `ERROR_PATH_NOT_FOUND`, or `ERROR_FILENAME_EXCED_RANGE` for a native path
/// too long.
///
/// A game path of `MAX_PATH` bytes or more is `ERROR_PATH_NOT_FOUND` on every system, as the game's Win32 ANSI calls
/// (`CreateFileA`, `DeleteFileA`, `CopyFileA`, ...) reported it; std's verbatim paths would reach past the limit on
/// Windows and report what is (not) there instead.
fn resolve(path: &[u8]) -> io::Result<PathBuf> {
    if path.len() >= MAX_PATH {
        return Err(coded_error(io::ErrorKind::NotFound, win32::PATH_NOT_FOUND));
    }
    native_path(path).map_err(|e| {
        if e.raw_os_error().is_some() {
            e
        } else if e.kind() == io::ErrorKind::InvalidInput {
            coded_error(io::ErrorKind::InvalidInput, win32::FILENAME_EXCED_RANGE)
        } else {
            coded_error(io::ErrorKind::NotFound, win32::PATH_NOT_FOUND)
        }
    })
}

/// A failed open or lookup of `native` as Win32 reports it: a missing entry whose directory is missing too is
/// `ERROR_PATH_NOT_FOUND` (POSIX; Windows' errors are its own).
fn missing_path(error: io::Error, native: &Path) -> io::Error {
    #[cfg(unix)]
    if errno_of(&error) == Some(libc::ENOENT) {
        let parent_exists = native.parent().is_none_or(|p| p.as_os_str().is_empty() || p.is_dir());
        if !parent_exists {
            return coded_error(io::ErrorKind::NotFound, win32::PATH_NOT_FOUND);
        }
    }
    #[cfg(windows)]
    let _ = native;
    error
}

// ------------------------------------------------------------------------------------------- paths

/// The attributes of a file or directory: Windows' own; POSIX: directory or archive, read-only when the owner may
/// not write, hidden for a dot name.
pub fn attributes_of(meta: &Metadata, name: &[u8]) -> u32 {
    #[cfg(windows)]
    {
        let _ = name;
        std::os::windows::fs::MetadataExt::file_attributes(meta)
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let mut attributes = if meta.is_dir() { ATTR_DIRECTORY } else { ATTR_ARCHIVE };
        if meta.mode() & 0o200 == 0 {
            attributes |= ATTR_READONLY;
        }
        if name.first() == Some(&b'.') && name != b"." && name != b".." {
            attributes |= ATTR_HIDDEN;
        }
        attributes
    }
}

fn file_name(path: &Path) -> Vec<u8> {
    path.file_name().map(|n| n.as_encoded_bytes().to_vec()).unwrap_or_default()
}

/// The attributes of the file or directory at a game path.
pub fn attributes(path: &[u8]) -> io::Result<u32> {
    let native = resolve(path)?;
    let meta = std::fs::metadata(&native).map_err(|e| missing_path(e, &native))?;
    Ok(attributes_of(&meta, &file_name(&native)))
}

/// Whether a game path names a directory.
pub fn is_directory(path: &[u8]) -> bool {
    native_path(path).is_ok_and(|p| p.is_dir())
}

/// Whether a game path can be opened for reading.
pub fn exists(path: &[u8]) -> bool {
    native_path(path).is_ok_and(|p| File::open(p).is_ok())
}

/// Sets or clears a file's read-only attribute (POSIX: the owner's write permission).
pub fn set_read_only(path: &[u8], read_only: bool) -> io::Result<()> {
    let native = resolve(path)?;
    let mut permissions = std::fs::metadata(&native).map_err(|e| missing_path(e, &native))?.permissions();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = permissions.mode() & 0o7777;
        permissions.set_mode(if read_only { mode & !0o222 } else { mode | 0o200 });
    }
    #[cfg(windows)]
    #[allow(clippy::permissions_set_readonly_false)] // Windows: only the attribute, as SetFileAttributes
    permissions.set_readonly(read_only);
    std::fs::set_permissions(&native, permissions)
}

/// Deletes a file; a directory or a read-only file is refused (`ERROR_ACCESS_DENIED`), as Win32's `DeleteFile`.
pub fn delete_file(path: &[u8]) -> io::Result<()> {
    let native = resolve(path)?;
    // Windows: `DeleteFile` opens the file for deletion first, so a file another handle holds without delete sharing
    // is `ERROR_SHARING_VIOLATION` even when it is read-only. std's delete ignores the read-only attribute, so the
    // checks below emulate it, after this open; every other failure is left to them.
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const DELETE: u32 = 0x0001_0000;
        const FILE_SHARE_ALL: u32 = 7;
        let probe = OpenOptions::new().access_mode(DELETE).share_mode(FILE_SHARE_ALL).open(&native);
        if let Err(e) = probe {
            if e.raw_os_error() == Some(win32::SHARING_VIOLATION as i32) {
                return Err(e);
            }
        }
    }
    let meta = std::fs::symlink_metadata(&native).map_err(|e| missing_path(e, &native))?;
    if meta.is_dir() || meta.permissions().readonly() {
        return Err(coded_error(io::ErrorKind::PermissionDenied, win32::ACCESS_DENIED));
    }
    std::fs::remove_file(&native)
}

/// Creates a directory (its parent must exist; `AlreadyExists`, `ERROR_ALREADY_EXISTS`, when it does).
pub fn create_directory(path: &[u8]) -> io::Result<()> {
    let native = resolve(path)?;
    std::fs::create_dir(&native).map_err(|e| missing_path(e, &native))
}

/// Removes an empty directory (`ERROR_DIR_NOT_EMPTY` when it is not). Windows: a read-only directory is refused
/// (`ERROR_ACCESS_DENIED`) and a file is not a directory (`ERROR_DIRECTORY`), as `RemoveDirectory` reports them.
pub fn remove_directory(path: &[u8]) -> io::Result<()> {
    let native = resolve(path)?;
    #[cfg(windows)]
    if let Ok(meta) = std::fs::symlink_metadata(&native) {
        if !meta.is_dir() {
            return Err(coded_error(io::ErrorKind::NotADirectory, win32::DIRECTORY));
        }
        if meta.permissions().readonly() {
            return Err(coded_error(io::ErrorKind::PermissionDenied, win32::ACCESS_DENIED));
        }
    }
    std::fs::remove_dir(&native).map_err(|e| {
        #[cfg(unix)]
        if matches!(errno_of(&e), Some(libc::ENOTEMPTY | libc::EEXIST)) {
            return coded_error(io::ErrorKind::DirectoryNotEmpty, win32::DIR_NOT_EMPTY);
        }
        missing_path(e, &native)
    })
}

/// The current directory in the game's form.
pub fn current_directory() -> io::Result<Vec<u8>> {
    crate::plat_core::path::game_path(&std::env::current_dir()?)
}

/// The temporary directory in the game's form, ending in a backslash (POSIX: `TMPDIR`, else `/tmp`, made canonical).
pub fn temp_directory() -> io::Result<Vec<u8>> {
    #[cfg(unix)]
    let native = {
        let mut native = match std::env::var_os("TMPDIR") {
            Some(value) if !value.is_empty() => PathBuf::from(value),
            _ => PathBuf::from("/tmp"),
        };
        if let Ok(canonical) = std::fs::canonicalize(&native) {
            native = canonical;
        }
        native
    };
    #[cfg(windows)]
    let native = std::env::temp_dir();
    let mut game = crate::plat_core::path::game_path(&native)?;
    if game.last() != Some(&b'\\') {
        game.push(b'\\');
    }
    Ok(game)
}

/// A new empty file in `directory` named as Win32's `GetTempFileName(directory, prefix, 0)` names one: the first three
/// bytes of `prefix`, four hexadecimal digits, `.TMP`. Its game path.
pub fn create_temp_file(directory: &[u8], prefix: &[u8]) -> io::Result<Vec<u8>> {
    use std::sync::atomic::{AtomicU32, Ordering};
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let mut base = directory.to_vec();
    if !base.is_empty() && base.last() != Some(&b'\\') && base.last() != Some(&b'/') {
        base.push(b'\\');
    }
    let prefix = &prefix[..prefix.len().min(3)];
    let start =
        std::process::id().wrapping_mul(7919).wrapping_add(COUNTER.fetch_add(1, Ordering::Relaxed).wrapping_add(1));
    for i in 0..0x10000u32 {
        let unique = start.wrapping_add(i) & 0xFFFF;
        if unique == 0 {
            continue;
        }
        let candidate = [&base, prefix, format!("{unique:04X}.TMP").as_bytes()].concat();
        if candidate.len() >= MAX_PATH {
            return Err(coded_error(io::ErrorKind::InvalidInput, win32::FILENAME_EXCED_RANGE));
        }
        let native = resolve(&candidate)?;
        match OpenOptions::new().write(true).create_new(true).open(&native) {
            Ok(_) => return Ok(candidate),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(missing_path(e, &native)),
        }
    }
    Err(coded_error(io::ErrorKind::AlreadyExists, win32::FILE_EXISTS))
}

/// A file's bytes.
pub fn read(path: &[u8]) -> io::Result<Vec<u8>> {
    std::fs::read(native_path(path)?)
}

/// A text file's bytes as the CRT's text mode reads them (CR LF as LF).
pub fn read_text(path: &[u8]) -> io::Result<Vec<u8>> {
    read(path).map(|raw| filter_crlf(&raw))
}

/// Opens a file for reading, or reading and writing; a directory is refused (`PermissionDenied`), as Win32's
/// `CreateFile` without backup semantics.
pub fn open(path: &[u8], write: bool) -> io::Result<File> {
    let file = OpenOptions::new().read(true).write(write).open(native_path(path)?)?;
    if file.metadata()?.is_dir() {
        return Err(io::Error::from(io::ErrorKind::PermissionDenied));
    }
    Ok(file)
}

/// Opens an existing file as the game's own files open (`FSFileSpec::Open`): for reading, writing or both (neither
/// reads). Windows: others may read the file meanwhile, not write or delete it. A directory is refused
/// (`ERROR_ACCESS_DENIED`).
pub fn open_with(path: &[u8], read: bool, write: bool) -> io::Result<File> {
    let native = resolve(path)?;
    let mut options = OpenOptions::new();
    options.read(read || !write).write(write);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 1;
        const FILE_FLAG_SEQUENTIAL_SCAN: u32 = 0x0800_0000;
        options.share_mode(FILE_SHARE_READ).custom_flags(FILE_FLAG_SEQUENTIAL_SCAN);
    }
    let file = options.open(&native).map_err(|e| missing_path(e, &native))?;
    if file.metadata().is_ok_and(|m| m.is_dir()) {
        return Err(coded_error(io::ErrorKind::PermissionDenied, win32::ACCESS_DENIED));
    }
    Ok(file)
}

/// Creates a new empty file; `AlreadyExists` (`ERROR_FILE_EXISTS`) when one is there, `ERROR_PATH_NOT_FOUND` when
/// its directory is not.
pub fn create_new(path: &[u8]) -> io::Result<()> {
    let native = resolve(path)?;
    match OpenOptions::new().write(true).create_new(true).open(&native) {
        Ok(_) => Ok(()),
        Err(e) => {
            #[cfg(unix)]
            match errno_of(&e) {
                Some(libc::EEXIST) => return Err(coded_error(io::ErrorKind::AlreadyExists, win32::FILE_EXISTS)),
                Some(libc::ENOENT | libc::ENOTDIR | libc::ENAMETOOLONG) => {
                    return Err(coded_error(io::ErrorKind::NotFound, win32::PATH_NOT_FOUND))
                }
                _ => {}
            }
            Err(e)
        }
    }
}

/// Copies a file (its permissions and write time with it); with `fail_if_exists` an existing destination is refused
/// (`ERROR_FILE_EXISTS`), as Win32's `CopyFile`. The source is looked at before a destination that does not resolve,
/// as `CopyFileA` opened it first: a missing source, or a directory (`ERROR_ACCESS_DENIED`), is what is reported.
pub fn copy(source: &[u8], destination: &[u8], fail_if_exists: bool) -> io::Result<()> {
    let from = resolve(source)?;
    let to = match resolve(destination) {
        Ok(to) => to,
        Err(e) => {
            let meta = std::fs::metadata(&from).map_err(|m| missing_path(m, &from))?;
            if meta.is_dir() {
                return Err(coded_error(io::ErrorKind::PermissionDenied, win32::ACCESS_DENIED));
            }
            return Err(e);
        }
    };
    #[cfg(windows)]
    {
        if fail_if_exists && std::fs::symlink_metadata(&to).is_ok() {
            return Err(coded_error(io::ErrorKind::AlreadyExists, win32::FILE_EXISTS));
        }
        std::fs::copy(&from, &to).map(|_| ())
    }
    #[cfg(unix)]
    {
        let mut input = File::open(&from).map_err(|e| missing_path(e, &from))?;
        let meta = input.metadata()?;
        if meta.is_dir() {
            return Err(coded_error(io::ErrorKind::PermissionDenied, win32::ACCESS_DENIED));
        }
        let mut options = OpenOptions::new();
        options.write(true);
        if fail_if_exists {
            options.create_new(true);
        } else {
            options.create(true).truncate(true);
        }
        let mut output = options.open(&to).map_err(|e| {
            if errno_of(&e) == Some(libc::EEXIST) {
                coded_error(io::ErrorKind::AlreadyExists, win32::FILE_EXISTS)
            } else {
                missing_path(e, &to)
            }
        })?;
        io::copy(&mut input, &mut output)?;
        let _ = output.set_permissions(meta.permissions());
        if let Ok(time) = meta.modified() {
            let _ = output.set_modified(time);
        }
        Ok(())
    }
}

/// A time as a Win32 `FILETIME`: 100 ns intervals since 1601-01-01 (0 before 1970).
pub fn file_time(time: std::time::SystemTime) -> u64 {
    const FILETIME_1970: u64 = 116_444_736_000_000_000;
    let since_1970 = time.duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    FILETIME_1970 + (since_1970.as_nanos() / 100) as u64
}

/// A file's size and last write time (a `FILETIME`, 0 when the system has none), from the open file.
pub fn size_and_write_time(path: &[u8]) -> io::Result<(u64, u64)> {
    let meta = open(path, false)?.metadata()?;
    Ok((meta.len(), meta.modified().map_or(0, file_time)))
}

// ------------------------------------------------------------------------------------------- directory search

/// One entry of a directory search.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindEntry {
    pub name: Vec<u8>,
    pub attributes: u32,
}

impl FindEntry {
    /// `.` or `..`.
    pub fn is_dots(&self) -> bool {
        matches!(self.name.as_slice(), b"." | b"..")
    }
}

/// A directory search in progress, as Win32's `FindFirstFile` / `FindNextFile` walk one: the entries matching a
/// pattern (`dir\*.txt`; `*` and `?` match any case), `.` and `..` included, in NTFS's order (ASCII case-insensitive,
/// then by bytes). Windows: the system's own search; POSIX: the matching entries read when the search starts.
#[derive(Debug)]
pub struct Search {
    #[cfg(unix)]
    entries: std::vec::IntoIter<FindEntry>,
    #[cfg(windows)]
    handle: windows::FindHandle,
}

impl Search {
    /// Starts a search -> the search and its first entry; `ERROR_FILE_NOT_FOUND` when nothing matches,
    /// `ERROR_PATH_NOT_FOUND` when the directory is missing.
    pub fn first(pattern: &[u8]) -> io::Result<(Search, FindEntry)> {
        #[cfg(unix)]
        {
            let mut entries = posix_find(pattern)?.into_iter();
            let first = entries.next().ok_or_else(|| coded_error(io::ErrorKind::NotFound, win32::FILE_NOT_FOUND))?;
            Ok((Search { entries }, first))
        }
        #[cfg(windows)]
        {
            let (handle, first) = windows::FindHandle::first(pattern)?;
            Ok((Search { handle }, first))
        }
    }

    /// The next entry, `None` past the last.
    pub fn next_entry(&mut self) -> io::Result<Option<FindEntry>> {
        #[cfg(unix)]
        {
            Ok(self.entries.next())
        }
        #[cfg(windows)]
        {
            self.handle.next()
        }
    }
}

/// The entries a search of `pattern` finds (see [`Search`]). `NotFound` when nothing matches.
pub fn find(pattern: &[u8]) -> io::Result<Vec<FindEntry>> {
    let (mut search, first) = Search::first(pattern)?;
    let mut entries = vec![first];
    while let Some(entry) = search.next_entry()? {
        entries.push(entry);
    }
    Ok(entries)
}

/// The POSIX search: the matching entries of the directory, sorted.
#[cfg(unix)]
fn posix_find(pattern: &[u8]) -> io::Result<Vec<FindEntry>> {
    let not_found = || coded_error(io::ErrorKind::NotFound, win32::FILE_NOT_FOUND);
    if pattern.is_empty() {
        return Err(not_found());
    }
    // the directory and the name pattern (the last component)
    let (directory, name): (Vec<u8>, &[u8]) = match pattern.iter().rposition(|&c| c == b'\\' || c == b'/') {
        Some(at) => (pattern[..=at].to_vec(), &pattern[at + 1..]),
        None if pattern.len() >= 2 && pattern[1] == b':' => ([&pattern[..2], b"\\"].concat(), &pattern[2..]),
        None => (b".".to_vec(), pattern),
    };
    if name.is_empty() {
        return Err(not_found()); // FindFirstFile("dir\") fails
    }
    let directory = resolve(&directory)?;
    let read_dir = std::fs::read_dir(&directory).map_err(|e| match errno_of(&e) {
        Some(libc::ENOENT | libc::ENOTDIR) => coded_error(io::ErrorKind::NotFound, win32::PATH_NOT_FOUND),
        _ => e,
    })?;
    let wild = name.iter().any(|&c| c == b'*' || c == b'?');
    let mut entries = Vec::new();
    let mut push = |entry_name: &[u8], full_path: &Path| {
        let matched = if wild { wildcard_match(name, entry_name) } else { compare_no_case(name, entry_name) == 0 };
        if !matched || entry_name.len() >= MAX_PATH {
            return;
        }
        // a dangling link is left out
        if let Ok(meta) = std::fs::metadata(full_path) {
            entries.push(FindEntry { name: entry_name.to_vec(), attributes: attributes_of(&meta, entry_name) });
        }
    };
    push(b".", &directory);
    push(b"..", &directory.join(".."));
    for item in read_dir.flatten() {
        push(item.file_name().as_encoded_bytes(), &item.path());
    }
    entries.sort_by(|a, b| compare_no_case(&a.name, &b.name).cmp(&0).then_with(|| a.name.cmp(&b.name)));
    if entries.is_empty() {
        return Err(not_found());
    }
    Ok(entries)
}

/// Windows: the system's directory search (`FindFirstFileA`: the game's ANSI paths, the short names and NTFS's
/// order as the original saw them), the handle owned and closed on drop.
#[cfg(windows)]
mod windows {
    use super::FindEntry;
    use std::io;
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_NO_MORE_FILES, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{FindClose, FindFirstFileA, FindNextFileA, WIN32_FIND_DATAA};

    #[derive(Debug)]
    pub(super) struct FindHandle(HANDLE);

    // SAFETY: the search handle is owned (closed once, on drop) and a kernel handle any thread may use, as std's
    // `OwnedHandle` is; `next` takes `&mut self`, so one thread uses it at a time
    unsafe impl Send for FindHandle {}

    fn entry(data: &WIN32_FIND_DATAA) -> FindEntry {
        let name: Vec<u8> = data.cFileName.iter().map(|&c| c as u8).take_while(|&c| c != 0).collect();
        FindEntry { name, attributes: data.dwFileAttributes }
    }

    impl FindHandle {
        pub(super) fn first(pattern: &[u8]) -> io::Result<(FindHandle, FindEntry)> {
            let end = pattern.iter().position(|&c| c == 0).unwrap_or(pattern.len());
            let pattern = std::ffi::CString::new(&pattern[..end]).expect("no NUL before the end");
            // SAFETY: `pattern` is NUL-terminated; `data` is a local `WIN32_FIND_DATAA` (plain data, zero is valid)
            unsafe {
                let mut data: WIN32_FIND_DATAA = std::mem::zeroed();
                let handle = FindFirstFileA(pattern.as_ptr().cast(), &mut data);
                if handle == INVALID_HANDLE_VALUE {
                    return Err(io::Error::last_os_error());
                }
                Ok((FindHandle(handle), entry(&data)))
            }
        }

        pub(super) fn next(&mut self) -> io::Result<Option<FindEntry>> {
            // SAFETY: the handle is a live search handle; `data` is a local `WIN32_FIND_DATAA`
            unsafe {
                let mut data: WIN32_FIND_DATAA = std::mem::zeroed();
                if FindNextFileA(self.0, &mut data) != 0 {
                    return Ok(Some(entry(&data)));
                }
                if GetLastError() == ERROR_NO_MORE_FILES {
                    return Ok(None);
                }
                Err(io::Error::last_os_error())
            }
        }
    }

    impl Drop for FindHandle {
        fn drop(&mut self) {
            // SAFETY: the handle is a live search handle, closed once
            unsafe {
                FindClose(self.0);
            }
        }
    }
}

// ------------------------------------------------------------------------------------------- streams

/// A file opened as the CRT's `fopen` opens it. A read in text mode (no `b`, no `+`) reads the whole file with CR LF
/// turned into LF; a read in binary mode is buffered; Windows: a write in text mode writes LF as CR LF, as the CRT
/// does (POSIX writes the bytes, LF lines the game reads back alike). Windows: others may read and write the file
/// while the stream is open, not delete it (the CRT's sharing).
#[derive(Debug)]
pub enum Stream {
    /// Every mode that writes.
    File(File),
    /// A read in binary mode.
    Reader(BufReader<File>),
    /// A read in text mode: the text, the file held open meanwhile.
    Text { text: Cursor<Vec<u8>>, file: File },
    /// Windows: a text mode that writes.
    #[cfg(windows)]
    TextWriter(File),
}

impl Stream {
    /// `fopen(path, mode)` of a game path (`r`, `w`, `a`, `+`, `b`, `t` as the CRT reads them).
    pub fn open(path: &[u8], mode: &[u8]) -> io::Result<Stream> {
        let native: PathBuf = resolve(path)?;
        let binary = mode.contains(&b'b');
        let (mode, text_read) = translate_mode(mode);
        let plus = mode.contains(&b'+');
        let mut options = OpenOptions::new();
        match mode.first() {
            Some(b'r') => options.read(true).write(plus),
            Some(b'w') => options.write(true).create(true).truncate(true).read(plus),
            Some(b'a') => options.append(true).create(true).read(plus),
            _ => return Err(coded_error(io::ErrorKind::InvalidInput, win32::INVALID_PARAMETER)),
        };
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            const FILE_SHARE_READ_WRITE: u32 = 3;
            options.share_mode(FILE_SHARE_READ_WRITE);
        }
        let mut file = options.open(native)?;
        if file.metadata()?.is_dir() {
            return Err(coded_error(io::ErrorKind::PermissionDenied, win32::ACCESS_DENIED));
        }
        if text_read {
            let mut raw = Vec::new();
            file.read_to_end(&mut raw)?;
            return Ok(Stream::Text { text: Cursor::new(filter_crlf(&raw)), file });
        }
        if mode.first() == Some(&b'r') && !plus {
            return Ok(Stream::Reader(BufReader::new(file)));
        }
        #[cfg(windows)]
        if !binary {
            return Ok(Stream::TextWriter(file));
        }
        #[cfg(unix)]
        let _ = binary;
        Ok(Stream::File(file))
    }

    /// The position in the file (`ftell`).
    pub fn position(&self) -> io::Result<u64> {
        match self {
            Stream::File(f) => {
                let mut f: &File = f;
                f.stream_position()
            }
            Stream::Reader(r) => {
                let mut f: &File = r.get_ref();
                Ok(f.stream_position()? - r.buffer().len() as u64)
            }
            Stream::Text { text, .. } => Ok(text.position()),
            #[cfg(windows)]
            Stream::TextWriter(f) => {
                let mut f: &File = f;
                f.stream_position()
            }
        }
    }
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Stream::File(f) => f.read(buf),
            Stream::Reader(r) => r.read(buf),
            Stream::Text { text, .. } => text.read(buf),
            #[cfg(windows)]
            Stream::TextWriter(f) => f.read(buf),
        }
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Stream::File(f) => f.write(buf),
            Stream::Reader(_) | Stream::Text { .. } => Err(io::Error::from(io::ErrorKind::PermissionDenied)),
            #[cfg(windows)]
            Stream::TextWriter(f) => {
                let mut text = Vec::with_capacity(buf.len() + buf.len() / 16);
                for &c in buf {
                    if c == b'\n' {
                        text.push(b'\r');
                    }
                    text.push(c);
                }
                f.write_all(&text)?;
                Ok(buf.len())
            }
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        match self {
            Stream::File(f) => f.flush(),
            Stream::Reader(_) | Stream::Text { .. } => Ok(()),
            #[cfg(windows)]
            Stream::TextWriter(f) => f.flush(),
        }
    }
}

impl Seek for Stream {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        match self {
            Stream::File(f) => f.seek(pos),
            Stream::Reader(r) => r.seek(pos),
            Stream::Text { text, .. } => text.seek(pos),
            #[cfg(windows)]
            Stream::TextWriter(f) => f.seek(pos),
        }
    }
}

// ------------------------------------------------------------------------------------------- mapped files

/// A file mapped read-only into memory, whole; unmapped on drop.
#[derive(Debug)]
pub struct MappedFile {
    address: std::ptr::NonNull<u8>,
    length: usize,
    #[cfg(windows)]
    mapping: windows_sys::Win32::Foundation::HANDLE,
}

// SAFETY: the mapping is owned (unmapped once, on drop), read-only and private, so moving it to another thread and
// reading it there is a read of immutable memory; the Windows mapping handle is a kernel handle any thread may close
unsafe impl Send for MappedFile {}

impl MappedFile {
    /// Maps an open file; an empty file cannot be mapped (`ERROR_FILE_INVALID`).
    pub fn map(file: &File) -> io::Result<MappedFile> {
        let length = usize::try_from(file.metadata()?.len())
            .map_err(|_| coded_error(io::ErrorKind::OutOfMemory, win32::NOT_ENOUGH_MEMORY))?;
        #[cfg(unix)]
        {
            use std::os::fd::AsRawFd;
            if length == 0 {
                return Err(coded_error(io::ErrorKind::InvalidInput, win32::FILE_INVALID));
            }
            // SAFETY: a read-only private mapping of an open descriptor, `length > 0`
            let address = unsafe {
                libc::mmap(std::ptr::null_mut(), length, libc::PROT_READ, libc::MAP_PRIVATE, file.as_raw_fd(), 0)
            };
            if address == libc::MAP_FAILED {
                return Err(io::Error::last_os_error());
            }
            let address = std::ptr::NonNull::new(address.cast()).ok_or_else(io::Error::last_os_error)?;
            Ok(MappedFile { address, length })
        }
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawHandle;
            use windows_sys::Win32::Foundation::CloseHandle;
            use windows_sys::Win32::System::Memory::{
                CreateFileMappingW, MapViewOfFile, FILE_MAP_READ, PAGE_READONLY, SEC_COMMIT,
            };
            // SAFETY: a read-only mapping of an open file handle; the mapping handle is closed on every failure
            unsafe {
                let mapping = CreateFileMappingW(
                    file.as_raw_handle(),
                    std::ptr::null(),
                    PAGE_READONLY | SEC_COMMIT,
                    0,
                    0,
                    std::ptr::null(),
                );
                if mapping.is_null() {
                    return Err(io::Error::last_os_error());
                }
                let view = MapViewOfFile(mapping, FILE_MAP_READ, 0, 0, 0);
                let Some(address) = std::ptr::NonNull::new(view.Value.cast::<u8>()) else {
                    let error = io::Error::last_os_error();
                    CloseHandle(mapping);
                    return Err(error);
                };
                Ok(MappedFile { address, length, mapping })
            }
        }
    }

    /// The file's bytes.
    pub fn bytes(&self) -> &[u8] {
        // SAFETY: the mapping is live, `length` readable bytes from `address`, until `self` drops
        unsafe { std::slice::from_raw_parts(self.address.as_ptr(), self.length) }
    }
}

impl Drop for MappedFile {
    fn drop(&mut self) {
        // SAFETY: `address` and `length` (and the mapping handle) came from a successful map, released once
        unsafe {
            #[cfg(unix)]
            libc::munmap(self.address.as_ptr().cast(), self.length);
            #[cfg(windows)]
            {
                use windows_sys::Win32::System::Memory::{UnmapViewOfFile, MEMORY_MAPPED_VIEW_ADDRESS};
                UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.address.as_ptr().cast() });
                windows_sys::Win32::Foundation::CloseHandle(self.mapping);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> (PathBuf, Vec<u8>) {
        let dir = std::env::temp_dir().join(format!("ee_game_file-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let game = crate::plat_core::path::game_path(&std::fs::canonicalize(&dir).unwrap()).unwrap();
        (dir, game)
    }

    fn join(dir: &[u8], name: &str) -> Vec<u8> {
        [dir, b"\\", name.as_bytes()].concat()
    }

    fn code<T: std::fmt::Debug>(result: io::Result<T>) -> u32 {
        error_code(&result.unwrap_err())
    }

    #[test]
    fn files_and_directories_by_game_path() {
        let (dir, game) = scratch("basic");
        let file = join(&game, "a.txt");
        std::fs::write(dir.join("a.txt"), b"one\r\ntwo\r\n").unwrap();
        assert!(exists(&file));
        assert_eq!(read(&file).unwrap(), b"one\r\ntwo\r\n");
        assert_eq!(read_text(&file).unwrap(), b"one\ntwo\n");
        assert_eq!(attributes(&file).unwrap() & ATTR_DIRECTORY, 0);
        set_read_only(&file, true).unwrap();
        assert_ne!(attributes(&file).unwrap() & ATTR_READONLY, 0);
        assert_eq!(delete_file(&file).unwrap_err().kind(), io::ErrorKind::PermissionDenied);
        set_read_only(&file, false).unwrap();
        delete_file(&file).unwrap();
        assert!(!exists(&file));
        assert_eq!(attributes(&file).unwrap_err().kind(), io::ErrorKind::NotFound);
        let sub = join(&game, "Sub");
        create_directory(&sub).unwrap();
        assert_eq!(create_directory(&sub).unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        assert!(is_directory(&sub));
        assert_eq!(delete_file(&sub).unwrap_err().kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(open(&sub, false).unwrap_err().kind(), io::ErrorKind::PermissionDenied);
        remove_directory(&sub).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn errors_report_the_win32_codes() {
        let (dir, game) = scratch("codes");
        let sub = join(&game, "Sub");
        assert_eq!(code(attributes(&join(&game, "nothing.txt"))), win32::FILE_NOT_FOUND);
        assert_eq!(code(attributes(&join(&game, "no\\nothing.txt"))), win32::PATH_NOT_FOUND);
        assert_eq!(code(open_with(&join(&game, "absent"), true, false)), win32::FILE_NOT_FOUND);
        assert_eq!(code(open_with(&join(&game, "no\\absent"), true, false)), win32::PATH_NOT_FOUND);
        assert_eq!(code(create_new(&join(&game, "no\\file.txt"))), win32::PATH_NOT_FOUND);
        create_directory(&sub).unwrap();
        assert_eq!(code(create_directory(&sub)), win32::ALREADY_EXISTS);
        assert_eq!(code(create_directory(&join(&game, "No\\Sub"))), win32::PATH_NOT_FOUND);
        assert_eq!(code(open_with(&sub, true, false)), win32::ACCESS_DENIED);
        let file = join(&game, "Sub\\x");
        create_new(&file).unwrap();
        assert_eq!(code(create_new(&file)), win32::FILE_EXISTS);
        assert_eq!(code(remove_directory(&sub)), win32::DIR_NOT_EMPTY);
        delete_file(&file).unwrap();
        assert_eq!(code(delete_file(&file)), win32::FILE_NOT_FOUND);
        remove_directory(&sub).unwrap();
        // a copy
        let (a, b) = (join(&game, "a.txt"), join(&game, "b.txt"));
        std::fs::write(dir.join("a.txt"), b"content").unwrap();
        copy(&a, &b, true).unwrap();
        assert_eq!(code(copy(&a, &b, true)), win32::FILE_EXISTS);
        copy(&a, &b, false).unwrap();
        assert_eq!(std::fs::read(dir.join("b.txt")).unwrap(), b"content");
        assert_eq!(code(copy(&join(&game, "none.txt"), &b, false)), win32::FILE_NOT_FOUND);
        // a mapping
        let mapped = MappedFile::map(&open_with(&a, true, false).unwrap()).unwrap();
        assert_eq!(mapped.bytes(), b"content");
        drop(mapped);
        let empty = join(&game, "empty");
        create_new(&empty).unwrap();
        assert_eq!(code(MappedFile::map(&open_with(&empty, true, false).unwrap())), win32::FILE_INVALID);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn temporary_files_are_named_as_win32_names_them() {
        let temp = temp_directory().unwrap();
        assert_eq!(temp[1], b':');
        assert_eq!(temp.last(), Some(&b'\\'));
        let (dir, game) = scratch("temp");
        let name = create_temp_file(&game, b"eeTest").unwrap();
        let text = String::from_utf8(name.clone()).unwrap();
        assert!(text.contains("\\eeT") && text.ends_with(".TMP"), "{text}");
        assert!(exists(&name));
        delete_file(&name).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_search_is_sorted_and_holds_the_dot_entries() {
        let (dir, game) = scratch("find");
        for name in ["b.txt", "A.TXT", "c.dat"] {
            std::fs::write(dir.join(name), b"").unwrap();
        }
        let names = |pattern: &str| -> Vec<Vec<u8>> {
            find(&join(&game, pattern)).map(|e| e.into_iter().map(|e| e.name).collect()).unwrap_or_default()
        };
        assert_eq!(names("*.txt"), [b"A.TXT".to_vec(), b"b.txt".to_vec()]);
        assert_eq!(names("*.*")[..2], [b".".to_vec(), b"..".to_vec()]);
        assert_eq!(names("C.DAT"), [b"c.dat".to_vec()]);
        assert_eq!(code(find(&join(&game, "*.none"))), win32::FILE_NOT_FOUND);
        assert_eq!(code(find(&join(&game, "none\\*.*"))), win32::PATH_NOT_FOUND);
        let (mut search, first) = Search::first(&join(&game, "c.dat")).unwrap();
        assert_eq!(first.name, b"c.dat");
        assert_eq!(search.next_entry().unwrap(), None);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_text_stream_reads_lf_lines_and_a_binary_one_the_bytes() {
        let (dir, game) = scratch("stream");
        let file = join(&game, "t.txt");
        let mut w = Stream::open(&file, b"wb").unwrap();
        w.write_all(b"x\r\ny").unwrap();
        drop(w);
        let mut text = Vec::new();
        Stream::open(&file, b"r").unwrap().read_to_end(&mut text).unwrap();
        assert_eq!(text, b"x\ny");
        let mut raw = Vec::new();
        let mut binary = Stream::open(&file, b"rb").unwrap();
        let mut first = [0; 1];
        binary.read_exact(&mut first).unwrap();
        assert_eq!(binary.position().unwrap(), 1);
        binary.read_to_end(&mut raw).unwrap();
        assert_eq!(raw, b"\r\ny");
        // closed before the directory goes: Windows does not delete a file another handle holds open
        drop(binary);
        assert!(Stream::open(&join(&game, "none"), b"rb").is_err());
        // a text-mode write: Windows' CRT writes CR LF, POSIX the bytes
        let mut w = Stream::open(&file, b"w").unwrap();
        w.write_all(b"a\nb").unwrap();
        drop(w);
        let expected: &[u8] = if cfg!(windows) { b"a\r\nb" } else { b"a\nb" };
        assert_eq!(read(&file).unwrap(), expected);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn file_time_counts_from_1601() {
        assert_eq!(file_time(std::time::UNIX_EPOCH), 116_444_736_000_000_000);
        assert_eq!(file_time(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1)), 116_444_736_010_000_000);
    }

    #[cfg(unix)]
    #[test]
    fn errno_maps_to_its_win32_twin() {
        assert_eq!(from_errno(0), 0);
        assert_eq!(from_errno(libc::ENOENT), 2);
        assert_eq!(from_errno(libc::ENOTDIR), 3);
        assert_eq!(from_errno(libc::EACCES), 5);
        assert_eq!(from_errno(libc::EEXIST), 183);
        assert_eq!(from_errno(libc::ENOTEMPTY), 145);
        assert_eq!(from_errno(libc::EAGAIN), 0x2000_0000 | libc::EAGAIN as u32);
        assert_eq!(error_code(&io::Error::from_raw_os_error(libc::ENOENT)), 2);
        assert_eq!(error_code(&coded_error(io::ErrorKind::Other, 131)), 131);
    }
}

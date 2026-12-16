//! Files and directories by game path, on std::fs. A game path is the game's Windows form in bytes (a volume or not,
//! either separator); [`native_path`] makes it the system's (POSIX: volumes and a case-insensitive lookup). The
//! Win32 behaviours the game relies on are kept on every system: a read-only file or a directory is not deleted,
//! a directory search is sorted as NTFS lists it and holds `.` and `..`, and a text-mode read turns CR LF into LF.

use std::fs::{File, Metadata, OpenOptions};
use std::io::{self, Cursor, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

pub use crate::plat_core::path::native_path;
use crate::plat_sys::text_mode::{filter_crlf, translate_mode};
use crate::plat_sys::wildcard::{compare_no_case, wildcard_match};

/// Win32's file attribute bits, as [`attributes`] reports them.
pub const ATTR_READONLY: u32 = 0x01;
pub const ATTR_HIDDEN: u32 = 0x02;
pub const ATTR_DIRECTORY: u32 = 0x10;
pub const ATTR_ARCHIVE: u32 = 0x20;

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
    let native = native_path(path)?;
    Ok(attributes_of(&std::fs::metadata(&native)?, &file_name(&native)))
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
    let native = native_path(path)?;
    let mut permissions = std::fs::metadata(&native)?.permissions();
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

/// Deletes a file; a directory or a read-only file is refused (`PermissionDenied`), as Win32's `DeleteFile`.
pub fn delete_file(path: &[u8]) -> io::Result<()> {
    let native = native_path(path)?;
    let meta = std::fs::symlink_metadata(&native)?;
    if meta.is_dir() || meta.permissions().readonly() {
        return Err(io::Error::from(io::ErrorKind::PermissionDenied));
    }
    std::fs::remove_file(&native)
}

/// Creates a directory (its parent must exist; `AlreadyExists` when it does).
pub fn create_directory(path: &[u8]) -> io::Result<()> {
    std::fs::create_dir(native_path(path)?)
}

/// Removes an empty directory.
pub fn remove_directory(path: &[u8]) -> io::Result<()> {
    std::fs::remove_dir(native_path(path)?)
}

/// The current directory in the game's form.
pub fn current_directory() -> io::Result<Vec<u8>> {
    crate::plat_core::path::game_path(&std::env::current_dir()?)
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

/// One entry of a directory search.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindEntry {
    pub name: Vec<u8>,
    pub attributes: u32,
}

/// The entries of a directory matching a pattern (`dir\*.txt`; `*` and `?` match any case), `.` and `..` included,
/// sorted as NTFS lists a directory (ASCII case-insensitive, then by bytes). `NotFound` when nothing matches.
pub fn find(pattern: &[u8]) -> io::Result<Vec<FindEntry>> {
    let not_found = || io::Error::from(io::ErrorKind::NotFound);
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
    let directory = native_path(&directory)?;
    let read_dir = std::fs::read_dir(&directory)?;
    let wild = name.iter().any(|&c| c == b'*' || c == b'?');
    let mut entries = Vec::new();
    let mut push = |entry_name: &[u8], full_path: &Path| {
        let matched = if wild { wildcard_match(name, entry_name) } else { compare_no_case(name, entry_name) == 0 };
        if !matched {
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

/// A file opened as the CRT's `fopen` opens it: a read in text mode (no `b`, no `+`) reads the whole file with CR LF
/// turned into LF; every other mode is the file itself.
#[derive(Debug)]
pub enum Stream {
    File(File),
    Text(Cursor<Vec<u8>>),
}

impl Stream {
    /// `fopen(path, mode)` of a game path (`r`, `w`, `a`, `+`, `b`, `t` as the CRT reads them).
    pub fn open(path: &[u8], mode: &[u8]) -> io::Result<Stream> {
        let native: PathBuf = native_path(path)?;
        let (mode, text_read) = translate_mode(mode);
        if text_read {
            return Ok(Stream::Text(Cursor::new(filter_crlf(&std::fs::read(native)?))));
        }
        let plus = mode.contains(&b'+');
        let mut options = OpenOptions::new();
        match mode.first() {
            Some(b'r') => options.read(true).write(plus),
            Some(b'w') => options.write(true).create(true).truncate(true).read(plus),
            Some(b'a') => options.append(true).create(true).read(plus),
            _ => return Err(io::Error::from(io::ErrorKind::InvalidInput)),
        };
        Ok(Stream::File(options.open(native)?))
    }

    /// The position in the file (`ftell`).
    pub fn position(&self) -> io::Result<u64> {
        match self {
            Stream::File(f) => {
                let mut f: &File = f;
                f.stream_position()
            }
            Stream::Text(t) => Ok(t.position()),
        }
    }
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Stream::File(f) => f.read(buf),
            Stream::Text(t) => t.read(buf),
        }
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Stream::File(f) => f.write(buf),
            Stream::Text(_) => Err(io::Error::from(io::ErrorKind::PermissionDenied)),
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        match self {
            Stream::File(f) => f.flush(),
            Stream::Text(_) => Ok(()),
        }
    }
}

impl Seek for Stream {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        match self {
            Stream::File(f) => f.seek(pos),
            Stream::Text(t) => t.seek(pos),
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
        assert_eq!(find(&join(&game, "*.none")).unwrap_err().kind(), io::ErrorKind::NotFound);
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
        Stream::open(&file, b"rb").unwrap().read_to_end(&mut raw).unwrap();
        assert_eq!(raw, b"x\r\ny");
        assert!(Stream::open(&join(&game, "none"), b"rb").is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn file_time_counts_from_1601() {
        assert_eq!(file_time(std::time::UNIX_EPOCH), 116_444_736_000_000_000);
        assert_eq!(file_time(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1)), 116_444_736_010_000_000);
    }
}

//! `FSPath` whole in Rust (LLE round 9): the search path's archives and directories in order, their adding and
//! removing, and every search ([`path_find`], [`path_list_directories`]).

use std::ffi::{CStr, CString};
use std::fs::File;
use std::io::{ErrorKind, Read};
use std::sync::Arc;

use crate::fs::archive_obj::ArchiveFile;
use crate::fs::error::{Error, Result};
use crate::fs::handle::FileHandle;
use crate::fs::memfile::MemoryBuffer;
use crate::fs::path::{path_find, path_list_directories};
use crate::fs::spec::{startup_directory, startup_volume, FileSpec, FsFileMut, FsFileRef, MemoryFile, TempSpec};
use crate::plat_sys::game_file::open_with;
use crate::ustring::compare;

/// A file found on a path: its spec and, for an archive's member, the decompressed bytes. It owns them, so it stays
/// usable after the path changes.
pub struct FoundFile(TempSpec);

impl FoundFile {
    /// The file.
    pub fn as_file(&self) -> FsFileRef<'_> {
        self.0 .0.as_file()
    }

    /// The file, mutably.
    pub fn as_file_mut(&mut self) -> FsFileMut<'_> {
        self.0 .0.as_file_mut()
    }

    /// The spec (borrowed).
    pub fn spec_mut(&mut self) -> &mut FileSpec {
        &mut self.0 .0
    }

    /// The file, owned.
    pub fn into_spec(self) -> TempSpec {
        self.0
    }

    /// The file as a handle the caller owns (freed by [`FileHandle::free`]).
    pub fn into_handle(self) -> FileHandle {
        FileHandle::own(self.0)
    }
}

/// A file of the path opened to be read whole ([`FsPath::open_whole`]).
pub enum WholeFile {
    /// A file of one of the path's directories, open.
    Disk(File),
    /// What the path's search found, not open yet.
    Found(FoundFile),
}

impl WholeFile {
    /// The file's bytes; None when it cannot be read.
    pub fn read(self) -> Option<Vec<u8>> {
        const K_FILE_ACCESS_READ: u32 = 1;
        match self {
            WholeFile::Disk(mut file) => {
                let mut data = Vec::new();
                file.read_to_end(&mut data).ok()?;
                Some(data)
            }
            WholeFile::Found(mut found) => {
                found.as_file_mut().open(K_FILE_ACCESS_READ).ok()?;
                let data = found.as_file().length().ok().and_then(|length| {
                    let mut data = vec![0; length as usize];
                    (length == 0 || found.as_file_mut().read(&mut data) == Ok(length as usize)).then_some(data)
                });
                let _ = found.as_file_mut().close();
                data
            }
        }
    }
}

/// Whether opening `name` in a directory finds what a search for it does: no pattern, stream or volume in it, and only
/// ASCII (the search reads other bytes in the system's code page).
fn opens_as_found(name: &[u8]) -> bool {
    !name.is_empty() && name.iter().all(|c| c.is_ascii() && !b"*?<>\":".contains(c))
}

/// Name a member before transferring the spec and contents to the returned file.
pub(super) fn new_archive_member(archive: &ArchiveFile, name: &[u8], member: MemoryBuffer) -> FoundFile {
    let mut spec = TempSpec::startup();
    archive.name_member(&mut spec.0, name);
    FoundFile(MemoryFile::with_spec(spec, member).into_spec())
}

/// `new FSFileSpec` (a fresh spec: the startup volume and directory, no file, closed) as a handle (freed by
/// [`FileHandle::free`]).
pub fn spec_object_new() -> FileHandle {
    let mut fresh = TempSpec::new();
    fresh.0.basic_init();
    fresh.0.init(startup_volume(), startup_directory());
    FileHandle::own(TempSpec::clone_from(&fresh.0))
}

/// `new FSMemoryFile(member, true)` as a handle (freed by [`FileHandle::free`]).
pub fn new_memory_file(member: MemoryBuffer) -> FileHandle {
    FileHandle::own_memory(MemoryFile::with_spec(TempSpec::startup(), member))
}

/// The search path. Shared as [`SharedPath`] by the game and its resource managers.
#[derive(Default)]
pub struct FsPath {
    archives: Vec<ArchiveFile>,
    directories: Vec<TempSpec>,
}

/// A search path shared by the game and its resource managers (the C++ `FSPath` and its reference count). Nobody changes
/// a shared path, so its readers need no lock: the game publishes a changed copy ([`FsPath::copy`]).
pub type SharedPath = Arc<FsPath>;

impl FsPath {
    /// A new shared path.
    pub fn into_shared(self) -> SharedPath {
        Arc::new(self)
    }

    /// The same path for a change to be made and published. This one stays as it is for those who still search it.
    pub fn copy(&self) -> Self {
        let mut archives: Vec<_> = self.archives.iter().map(|a| ArchiveFile::new(Some(a.archive_file()))).collect();
        for archive in &mut archives {
            let _ = archive.open();
        }
        Self { archives, directories: self.directories.iter().map(|d| TempSpec::clone_from(&d.0)).collect() }
    }

    /// Search a single startup-relative directory. The path owns the copied
    /// directory, so callers can use it without retaining a file spec.
    pub fn startup_directory_path(subdirectory: &[u8]) -> Self {
        let mut path = Self::default();
        path.add_startup_directory(subdirectory, true);
        path
    }

    /// Adds a startup-relative directory, last or first.
    pub fn add_startup_directory(&mut self, subdirectory: &[u8], append: bool) {
        let mut dir = TempSpec::startup();
        let mut bytes = dir.0.directory.bytes().to_vec();
        bytes.extend_from_slice(subdirectory);
        dir.0.directory.assign_bytes(&bytes);
        self.add_directory(&dir.0, append);
    }

    /// `AddArchive(inArchive, inAppend)`: every archive closed, a copy added last (`append`) or first, every archive
    /// opened again.
    pub fn add_archive(&mut self, archive: &ArchiveFile, append: bool) {
        let copy = ArchiveFile::new(Some(archive.archive_file()));
        for a in &mut self.archives {
            a.close();
        }
        if append {
            self.archives.push(copy);
        } else {
            self.archives.insert(0, copy);
        }
        for a in &mut self.archives {
            let _ = a.open();
        }
    }

    /// `AddDirectory(inDirectory, inAppend)`: a copy added last or first.
    pub fn add_directory(&mut self, directory: &FileSpec, append: bool) {
        let copy = TempSpec::clone_from(directory);
        if append {
            self.directories.push(copy);
        } else {
            self.directories.insert(0, copy);
        }
    }

    /// Number of archives in the path (`GetArchiveCount()`).
    pub fn archive_count(&self) -> usize {
        self.archives.len()
    }

    /// Number of directories in the path (`GetDirectoryCount()`).
    pub fn directory_count(&self) -> usize {
        self.directories.len()
    }

    /// Shared reference to the archive at `index`, if in bounds.
    pub fn archive(&self, index: usize) -> Option<&ArchiveFile> {
        self.archives.get(index)
    }

    /// Shared reference to the directory spec at `index`, if in bounds.
    pub fn directory(&self, index: usize) -> Option<&FileSpec> {
        self.directories.get(index).map(|d| &d.0)
    }

    /// `FindFile(inName, outFile, outDirectory)`: the directories first, then the archives; the file (a spec, or a
    /// memory file named after its archive), and its directory in `out_directory`; kErrorNotFound when neither has
    /// it.
    pub fn find_file(&self, name: &[u8], out_directory: &mut FileSpec) -> Result<FoundFile> {
        path_find(&self.directories, &self.archives, name, Some(out_directory)).map(FoundFile)
    }

    pub fn find_owned(&self, name: &[u8]) -> Result<FoundFile> {
        path_find(&self.directories, &self.archives, name, None).map(FoundFile)
    }

    /// The file [`find_owned`](Self::find_owned) finds, opened to be read whole. A file of the directories is opened
    /// by its name, without the directory search that tells how the name is written on the disk.
    pub fn open_whole(&self, name: &[u8]) -> Result<WholeFile> {
        let name = crate::ustring::until_nul(name);
        let plain = |d: &TempSpec| d.0.file.is_empty() && d.0.directory.ends_with(b"\\");
        if opens_as_found(name) && self.directories.iter().all(plain) {
            let mut missing = 0;
            for directory in &self.directories {
                let path = [directory.0.volume.bytes(), directory.0.directory.bytes(), name].concat();
                match open_with(&path, true, false) {
                    Ok(file) => return Ok(WholeFile::Disk(file)),
                    Err(e) if e.kind() == ErrorKind::NotFound => missing += 1,
                    // there, but not to be opened: the search has the last word on what that means
                    Err(_) => break,
                }
            }
            if missing == self.directories.len() && self.archives.is_empty() {
                return Err(Error::NotFound);
            }
        }
        self.find_owned(name).map(WholeFile::Found)
    }

    pub fn has_file_bytes(&self, name: &[u8]) -> bool {
        self.find_owned(name).is_ok()
    }

    /// `GetFileArchiveStatus`: None when the path lacks the file; else whether it was found in
    /// an archive (its volume, directory and file differ from the directory's it was found in).
    pub fn is_archived(&self, name: &[u8]) -> Option<bool> {
        let mut directory = TempSpec::startup();
        let mut found = self.find_file(name, &mut directory.0).ok()?;
        let d = &directory.0;
        let f = found.spec_mut();
        Some((&f.volume, &f.directory, &f.file) != (&d.volume, &d.directory, &d.file))
    }

    /// `ListFiles`' searches into `out` (the list already cleared): every archive's matching members, then the
    /// files of each directory; the directories' last search result (the archives' when there is no directory).
    pub fn list_into(&self, pattern: &CStr, out: &mut FsNameList) -> Result<()> {
        let mut result = Ok(());
        let pat_bytes = pattern.to_bytes();
        for a in &self.archives {
            for name in a.list_matching(pat_bytes) {
                if let Ok(c) = CString::new(name) {
                    out.insert(&c);
                }
            }
            result = Ok(());
        }
        path_list_directories(
            &self.directories,
            pattern,
            result,
            &mut |name| out.insert(name),
            startup_volume(),
            startup_directory(),
        )
    }
}

/// Unique file names kept in the original's order (`compare`).
#[derive(Debug, Default)]
pub struct FsNameList {
    names: Vec<CString>,
}

impl FsNameList {
    pub const fn new() -> Self {
        Self { names: Vec::new() }
    }

    pub fn names(&self) -> &[CString] {
        &self.names
    }

    pub fn clear(&mut self) {
        self.names.clear();
    }

    pub fn insert(&mut self, name: &CStr) {
        let at = self.names.binary_search_by(|n| compare(n.as_bytes(), name.to_bytes()));
        if let Err(i) = at {
            self.names.insert(i, name.to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plat_core::path::game_path;

    #[test]
    fn startup_searches_own_their_directory_and_do_not_modify_each_other() {
        let startup = startup_directory().bytes().to_vec();
        let data = FsPath::startup_directory_path(br"data\");
        let civs = FsPath::startup_directory_path(br"Users\default\Civilizations\");
        assert_eq!(data.directory_count(), 1);
        assert_eq!(data.directory(0).unwrap().directory.bytes(), [startup.as_slice(), br"data\"].concat());
        assert_eq!(
            civs.directory(0).unwrap().directory.bytes(),
            [startup.as_slice(), br"Users\default\Civilizations\"].concat()
        );
        assert_eq!(startup_directory().bytes(), startup);
    }

    #[test]
    fn a_file_read_whole_is_the_one_a_search_finds() {
        let base = std::env::temp_dir().join(format!("ee_open_whole_{}", std::process::id()));
        for (file, bytes) in [("a/m/one.bin", &b"first"[..]), ("b/m/one.bin", b"second"), ("b/m/two.bin", b"")] {
            let file = base.join(file);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, bytes).unwrap();
        }
        // a directory of the first folder hides the second folder's file, and is no file itself
        std::fs::create_dir_all(base.join("a/m/three.bin")).unwrap();
        std::fs::write(base.join("b/m/three.bin"), b"hidden").unwrap();
        let mut path = FsPath::default();
        for folder in ["a", "b", "missing"] {
            let mut directory = game_path(&base.join(folder)).unwrap();
            directory.push(b'\\');
            let mut spec = TempSpec::startup();
            spec.0.init_path(&directory, startup_volume(), startup_directory());
            path.add_directory(&spec.0, true);
        }
        let read = |name: &[u8]| path.open_whole(name).ok().and_then(WholeFile::read);
        assert_eq!(read(b"m\\one.bin").as_deref(), Some(&b"first"[..]));
        assert_eq!(read(b"M\\ONE.BIN").as_deref(), Some(&b"first"[..]));
        assert_eq!(read(b"m\\two.bin").as_deref(), Some(&b""[..]));
        assert_eq!(read(b"m\\two.b?n").as_deref(), Some(&b""[..]));
        assert_eq!(read(b"m\\three.bin"), None);
        assert!(matches!(path.open_whole(b"m\\four.bin"), Err(Error::NotFound)));
        for name in [&b"m\\one.bin"[..], b"m\\two.bin", b"m\\two.b?n", b"m\\three.bin", b"m\\four.bin", b""] {
            assert_eq!(read(name), path.find_owned(name).ok().and_then(|found| WholeFile::Found(found).read()));
        }
        std::fs::remove_dir_all(&base).unwrap();
    }

    fn spec(file: &str) -> TempSpec {
        let mut s = TempSpec::new();
        s.0.file.assign_bytes(file.as_bytes());
        s
    }

    #[test]
    fn directories_and_archives_keep_their_order_and_owners() {
        let mut p = FsPath::default();
        let (a, b, c) = (spec("a"), spec("b"), spec("c"));
        p.add_directory(&a.0, true);
        p.add_directory(&b.0, true);
        p.add_directory(&c.0, false);
        assert_eq!(p.directory_count(), 3);
        assert_eq!(p.directory(0).unwrap().file.bytes(), b"c");
        assert!(p.directory(3).is_none());
        // an archive (never opened: no file) is copied in and deleted with the path
        let archive = ArchiveFile::new(Some(&TempSpec::new().0));
        p.add_archive(&archive, true);
        assert_eq!(p.archive_count(), 1);
        assert!(p.archive(0).is_some());
        assert!(p.archive(1).is_none());
    }

    #[test]
    fn a_path_with_another_archive_leaves_the_shared_one_alone() {
        fn shared_between_threads<T: Send + Sync>(value: T) -> T {
            value
        }
        let mut data = FsPath::default();
        data.add_directory(&spec("a").0, true);
        let data = shared_between_threads(data.into_shared());
        let with = |path: &FsPath, name| {
            let mut next = path.copy();
            next.add_archive(&ArchiveFile::new(Some(&spec(name).0)), true);
            next
        };
        let one = with(&data, "one");
        let two = with(&one, "two");
        assert_eq!((data.archive_count(), one.archive_count(), two.archive_count()), (0, 1, 2));
        let names = [0, 1].map(|i| two.archive(i).unwrap().archive_file().file.bytes().to_vec());
        assert_eq!(names, [b"one".to_vec(), b"two".to_vec()]);
        assert_eq!(two.directory(0).unwrap().file.bytes(), b"a");
    }

    #[test]
    fn a_name_list_keeps_the_sets_order_once_each() {
        let mut l = FsNameList::new();
        assert!(l.names().is_empty());
        for n in [c"b.cpn", c"A.cpn", c"a.cpn", c"b.cpn"] {
            l.insert(n);
        }
        let got: Vec<&[u8]> = l.names().iter().map(|n| n.as_bytes()).collect();
        assert_eq!(got, [&b"A.cpn"[..], b"a.cpn", b"b.cpn"]);
        l.clear();
        assert!(l.names().is_empty());
        l.insert(c"new.cpn");
        assert_eq!(l.names()[0].as_bytes(), b"new.cpn");
    }
}

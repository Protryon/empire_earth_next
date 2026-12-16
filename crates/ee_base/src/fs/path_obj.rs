//! `FSPath` whole in Rust (LLE round 9): the search path's archives and directories in order, their adding and
//! removing, and every search ([`path_find`], [`path_list_directories`]).

use std::ffi::{c_void, CStr, CString};
use std::sync::{Arc, Mutex};

use crate::fs::archive_obj::EeFsArchiveObj;
use crate::fs::memfile::EeFsMemFile;
use crate::fs::path::{path_find, path_list_directories};
use crate::fs::spec::{
    startup_directory, startup_volume, EeFsSpec, EeFsString, FsFileMut, FsFileRef, MemoryFile, TempSpec,
};
use crate::fs::status;
use crate::ustring::compare as ustring_compare;

/// A file found on a path: its spec and, for an archive's member, the decompressed bytes. It owns them, so it stays
/// usable after the path changes.
pub struct FoundFile(TempSpec);

impl FoundFile {
    pub fn file(&self) -> FsFileRef<'_> {
        self.0 .0.as_file()
    }

    pub fn file_mut(&mut self) -> FsFileMut<'_> {
        self.0 .0.as_file_mut()
    }

    /// The spec (borrowed).
    pub fn spec_mut(&mut self) -> &mut EeFsSpec {
        &mut self.0 .0
    }

    /// The file as a handle the caller owns (freed by [`delete_found_file`]).
    pub fn into_raw(self) -> *mut EeFsSpec {
        into_handle(self.0)
    }
}

/// A file made a handle (`FSFileSpec*`, a memory file's too) for the game's records; [`delete_found_file`] frees it.
pub fn into_handle(file: TempSpec) -> *mut EeFsSpec {
    Box::into_raw(Box::new(file)).cast()
}

/// Name a member before transferring the spec and contents to the returned file.
pub(super) fn new_archive_member(archive: &EeFsArchiveObj, name: &EeFsString, member: EeFsMemFile) -> FoundFile {
    let mut spec = TempSpec::startup();
    archive.name_member(&mut spec.0, name);
    FoundFile(MemoryFile::with_spec(spec, member).into_spec())
}

/// `new FSFileSpec` (a fresh spec: the startup volume and directory, no file, closed) as a handle.
pub fn spec_object_new() -> *mut EeFsSpec {
    let mut fresh = TempSpec::new();
    fresh.0.basic_init();
    fresh.0.init(startup_volume(), startup_directory());
    into_handle(TempSpec::clone_from(&fresh.0))
}

/// `new FSMemoryFile(member, true)` as a handle.
pub fn new_memory_file(member: EeFsMemFile) -> *mut c_void {
    into_handle(MemoryFile::with_spec(TempSpec::startup(), member).into_spec()).cast()
}

/// `delete file` of a file handle ([`into_handle`] and the makers above; NULL: nothing).
///
/// # Safety
/// `file` is NULL or a handle the caller owns, not used again.
pub unsafe fn delete_found_file(file: *mut c_void) {
    if !file.is_null() {
        // SAFETY: the caller's contract; a handle is a boxed `TempSpec` (`repr(transparent)` over `EeFsSpec`)
        drop(unsafe { Box::from_raw(file.cast::<TempSpec>()) });
    }
}

/// The search path. Shared as `Arc<FsPath>` by the game and its resource managers.
#[derive(Default)]
pub struct FsPath {
    #[allow(clippy::vec_box)] // boxed so archive addresses remain stable across Vec reallocations
    archives: Vec<Box<EeFsArchiveObj>>,
    directories: Vec<TempSpec>,
}

// SAFETY: a path owns its directory specs and archives outright (no handle or string is shared with another
// object), so it may move to another thread; shared use goes through [`SharedPath`]'s mutex.
unsafe impl Send for FsPath {}

/// A search path shared by the game and its resource managers (the C++ `FSPath` and its reference count): adding an
/// archive through one owner is seen by every other.
pub type SharedPath = Arc<Mutex<FsPath>>;

/// The borrowed address of a shared path, for a resource manager that keeps it as an opaque handle (the texture
/// manager's host operations). The handle stays valid while the caller's `Arc` (or a reference taken with
/// [`retain_handle`]) lives.
pub fn shared_handle(path: &SharedPath) -> usize {
    Arc::as_ptr(path).expose_provenance()
}

/// Takes one more reference to the path behind `handle` (`Arc::increment_strong_count`).
///
/// # Safety
/// `handle` is from [`shared_handle`] and its path is still alive.
pub unsafe fn retain_handle(handle: usize) {
    // SAFETY: the caller's contract
    unsafe { Arc::increment_strong_count(std::ptr::with_exposed_provenance::<Mutex<FsPath>>(handle)) }
}

/// Gives back a reference taken with [`retain_handle`]; the last one frees the path.
///
/// # Safety
/// The caller owns a reference taken with [`retain_handle`] on `handle` and does not use it again.
pub unsafe fn release_handle(handle: usize) {
    // SAFETY: the caller's contract
    unsafe { Arc::decrement_strong_count(std::ptr::with_exposed_provenance::<Mutex<FsPath>>(handle)) }
}

/// The shared path behind a handle.
///
/// # Safety
/// `handle` is from [`shared_handle`] and a reference to it is held for `'a`.
pub unsafe fn from_handle<'a>(handle: usize) -> &'a Mutex<FsPath> {
    // SAFETY: the caller's contract
    unsafe { &*std::ptr::with_exposed_provenance::<Mutex<FsPath>>(handle) }
}

impl FsPath {
    /// A new shared path.
    pub fn into_shared(self) -> SharedPath {
        Arc::new(Mutex::new(self))
    }

    /// Search a single startup-relative directory. The path owns the copied
    /// directory, so callers can use it without retaining a file spec.
    pub fn startup_directory_path(subdirectory: &[u8]) -> Self {
        let mut dir = TempSpec::startup();
        let mut bytes = dir.0.directory.bytes().to_vec();
        bytes.extend_from_slice(subdirectory);
        dir.0.directory.assign_bytes(&bytes);
        let mut path = Self::default();
        path.add_directory(&dir.0, true);
        path
    }

    /// `AddArchive(inArchive, inAppend)`: every archive closed, a copy added last (`append`) or first, every archive
    /// opened again.
    pub fn add_archive(&mut self, archive: &EeFsArchiveObj, append: bool) {
        let copy = Box::new(EeFsArchiveObj::new(Some(archive.archive_file())));
        for a in &mut self.archives {
            a.close();
        }
        if append {
            self.archives.push(copy);
        } else {
            self.archives.insert(0, copy);
        }
        for a in &mut self.archives {
            a.open();
        }
    }

    /// `AddDirectory(inDirectory, inAppend)`: a copy added last or first.
    pub fn add_directory(&mut self, directory: &EeFsSpec, append: bool) {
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
    pub fn archive(&self, index: usize) -> Option<&EeFsArchiveObj> {
        self.archives.get(index).map(|a| &**a)
    }

    /// Shared reference to the directory spec at `index`, if in bounds.
    pub fn directory(&self, index: usize) -> Option<&EeFsSpec> {
        self.directories.get(index).map(|d| &d.0)
    }

    /// `FindFile(inName, outFile, outDirectory)`: the directories first, then the archives; a new `FSFileSpec` (or a
    /// memory file named after its archive) in `*out_file`; kErrorNotFound when neither has it.
    pub fn find_file(&self, name: &EeFsString, out_file: &mut *mut EeFsSpec, out_directory: &mut EeFsSpec) -> i32 {
        match self.lookup(name, out_directory) {
            Ok(file) => {
                *out_file = file.into_raw();
                status::OK
            }
            Err(status) => status,
        }
    }

    pub fn find_owned(&self, name: &[u8]) -> Result<FoundFile, i32> {
        let name = crate::ustring::OwnedUString::from_bytes(name);
        self.lookup(&name, &mut TempSpec::startup().0)
    }

    fn lookup(&self, name: &EeFsString, out_directory: &mut EeFsSpec) -> Result<FoundFile, i32> {
        let mut file = TempSpec::startup();
        let mut member: Option<EeFsMemFile> = None;
        let mut archive = 0usize;
        let result = path_find(
            &self.directories,
            &self.archives,
            name,
            &mut file.0,
            out_directory,
            &mut member,
            &mut archive,
            startup_volume(),
            startup_directory(),
        );
        if result != status::OK {
            return Err(result);
        }
        if let Some(member) = member {
            let mut lowered = crate::ustring::OwnedUString::from_bytes(name.bytes());
            lowered.change_case(false);
            Ok(new_archive_member(&self.archives[archive], &lowered, member))
        } else {
            Ok(FoundFile(TempSpec::clone_from(&file.0)))
        }
    }

    /// `FindFile(inName)`: whether the path has the file (the found file deleted).
    pub fn has_file(&self, name: &EeFsString) -> i32 {
        let mut directory = TempSpec::startup();
        let mut file = TempSpec::startup();
        let mut member: Option<EeFsMemFile> = None;
        let mut archive = 0usize;
        path_find(
            &self.directories,
            &self.archives,
            name,
            &mut file.0,
            &mut directory.0,
            &mut member,
            &mut archive,
            startup_volume(),
            startup_directory(),
        )
    }

    /// `FindFile(inName)` taking a Rust byte slice.
    pub fn has_file_bytes(&self, name: &[u8]) -> i32 {
        let text = crate::ustring::OwnedUString::from_bytes(name);
        self.has_file(&text)
    }

    /// `GetFileArchiveStatus(inName, outArchived)`: false when the path lacks the file; else whether it was found in
    /// an archive (its volume, directory and file differ from the directory's it was found in).
    pub fn archive_status(&self, name: &EeFsString, archived: &mut bool) -> bool {
        let mut directory = TempSpec::startup();
        let mut file = TempSpec::startup();
        let mut member: Option<EeFsMemFile> = None;
        let mut archive = 0usize;
        if path_find(
            &self.directories,
            &self.archives,
            name,
            &mut file.0,
            &mut directory.0,
            &mut member,
            &mut archive,
            startup_volume(),
            startup_directory(),
        ) != status::OK
        {
            return false;
        }
        let d = &directory.0;
        let mut mem_spec = TempSpec::startup();
        let f = if member.is_some() {
            let mut lowered = crate::ustring::OwnedUString::from_bytes(name.bytes());
            lowered.change_case(false);
            self.archives[archive].name_member(&mut mem_spec.0, &lowered);
            &mem_spec.0
        } else {
            &file.0
        };
        *archived = !(ustring_compare(f.volume.bytes(), d.volume.bytes()) == 0
            && ustring_compare(f.directory.bytes(), d.directory.bytes()) == 0
            && ustring_compare(f.file.bytes(), d.file.bytes()) == 0);
        true
    }

    /// `ListFiles`' searches into `out` (the list already cleared): every archive's matching members, then the
    /// files of each directory; the directories' last search result (the archives' when there is no directory).
    pub fn list_into(&self, pattern: &CStr, out: &mut FsNameList) -> i32 {
        let mut result = status::OK;
        let pat_bytes = pattern.to_bytes();
        for a in &self.archives {
            for name in a.list_matching(pat_bytes) {
                if let Ok(c) = CString::new(name) {
                    out.insert(&c);
                }
            }
            result = status::OK;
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

/// Unique file names kept in the original `std::set<UString>` order.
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
        let at = self.names.binary_search_by(|n| ustring_compare(n.as_bytes(), name.to_bytes()).cmp(&0));
        if let Err(i) = at {
            self.names.insert(i, name.to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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

    fn spec(file: &str) -> TempSpec {
        let mut s = TempSpec::new();
        s.0.file.assign_str(file);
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
        let archive = EeFsArchiveObj::new(Some(&TempSpec::new().0));
        p.add_archive(&archive, true);
        assert_eq!(p.archive_count(), 1);
        assert!(p.archive(0).is_some());
        assert!(p.archive(1).is_none());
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

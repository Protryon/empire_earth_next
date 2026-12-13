//! `FSPath` whole in Rust (LLE round 9): the search path's archives and directories in order, their adding and
//! removing, and every search ([`path_find`], [`path_list_directories`]).

use std::ffi::{c_void, CStr, CString};

use crate::fs::archive_obj::EeFsArchiveObj;
use crate::fs::ffi::ee_fs_mem_finish;
use crate::fs::memfile::EeFsMemFile;
use crate::fs::path::{path_find, path_list_directories};
use crate::fs::spec::{
    startup_directory, startup_volume, EeFsMemFileObj, EeFsSpec, EeFsString, TempSpec, EE_FS_KIND_MEMORY,
};
use crate::fs::status;
use crate::ustring::compare as ustring_compare;

fn rust_spec_new(spec: &EeFsSpec) -> *mut EeFsSpec {
    Box::into_raw(Box::new(TempSpec::clone_from(spec).into_inner()))
}

fn rust_memory_file_new(mut spec: TempSpec, member: EeFsMemFile) -> *mut EeFsSpec {
    spec.0.kind = EE_FS_KIND_MEMORY;
    let file = EeFsMemFileObj {
        spec: spec.into_inner(),
        temporary_file_name: EeFsString::new(),
        state: Box::into_raw(Box::new(member)),
        owns_state: true,
    };
    Box::into_raw(Box::new(file)).cast()
}

/// Name a member before transferring the spec and contents to the returned file.
pub(super) fn new_archive_member(archive: &EeFsArchiveObj, name: &EeFsString, member: EeFsMemFile) -> *mut EeFsSpec {
    let mut spec = TempSpec::startup();
    archive.name_member(&mut spec.0, name);
    rust_memory_file_new(spec, member)
}

/// An `FSPath` object (lle/FSPath.h): `UReferenceCounter`'s vtable pointer and count, then its Rust path.
#[repr(C)]
struct PathObj {
    vtable: *const c_void,
    count: u32,
    rust: *mut EeFsPath,
}

/// `new FSPath` made in Rust: reference-counted object (`UReferenceCounter`'s kind word and count, then its Rust
/// path); one reference. Its last `Dereference` frees it by its kind.
pub fn path_object_from(path: EeFsPath) -> *mut c_void {
    unsafe fn delete(object: *mut c_void) {
        let o = Box::from_raw(object.cast::<PathObj>());
        drop(Box::from_raw(o.rust));
    }
    // SAFETY: the deletion frees exactly this kind's objects
    let kind = unsafe { crate::util::refcount::ee_ref_kind_rust(crate::util::refcount::EeRefKind::FsPathRust, delete) };
    let rust = Box::into_raw(Box::new(path));
    Box::into_raw(Box::new(PathObj { vtable: kind as *const c_void, count: 1, rust })).cast()
}

/// `new FSFileSpec` (a copy of a fresh spec: the startup volume and directory, no file, closed).
pub fn spec_object_new() -> *mut EeFsSpec {
    let mut fresh = TempSpec::new();
    fresh.0.basic_init();
    fresh.0.init(startup_volume(), startup_directory());
    rust_spec_new(&fresh.0)
}

/// Search the retained path. On failure the caller's output is unchanged.
///
/// # Safety
/// `path` is a live counted `FSPath` with no concurrent mutation.
pub unsafe fn path_find_file_status(path: *mut c_void, name: &CStr, out: &mut *mut EeFsSpec) -> i32 {
    let name = crate::ustring::OwnedUString::from_bytes(name.to_bytes());
    let mut directory = TempSpec::startup();
    let search = &*(*path.cast::<PathObj>()).rust;
    search.find_file(&name, out, &mut directory.0)
}

/// `new FSMemoryFile(member, true)` as its `FSFileSpec`.
pub fn new_memory_file(member: EeFsMemFile) -> *mut c_void {
    rust_memory_file_new(TempSpec::startup(), member).cast()
}

/// `delete static_cast<FSFileSpec*>(file)` of a file found by `FSPath` (a memory file too).
///
/// # Safety
/// `file` is a live `FSFileSpec` the caller owns.
pub unsafe fn delete_found_file(file: *mut c_void) {
    let spec = file.cast::<EeFsSpec>();
    if spec.is_null() {
        return;
    }
    if (*spec).kind == EE_FS_KIND_MEMORY {
        let EeFsMemFileObj { mut spec, mut temporary_file_name, state, owns_state } =
            *Box::from_raw(spec.cast::<EeFsMemFileObj>());
        ee_fs_mem_finish(state, owns_state, &mut spec.stream, &temporary_file_name);
        temporary_file_name.free();
        drop(TempSpec(spec));
    } else {
        drop(TempSpec(*Box::from_raw(spec)));
    }
}

/// Retain a nonzero sound manager path.
pub fn path_reference_handle(path: usize) {
    if path != 0 {
        // SAFETY: `path` is a live `FSPath` handle.
        unsafe { crate::util::refcount::reference(path as *mut c_void) };
    }
}

/// Release a nonzero sound manager path.
pub fn path_dereference_handle(path: usize) {
    if path != 0 {
        // SAFETY: `path` is a live `FSPath` handle.
        unsafe { crate::util::refcount::release(path as *mut c_void) };
    }
}

/// Safe handle wrapper for finding a file in an `FSPath` handle. Returns 0 when not found or `path == 0`.
pub fn path_find_file_handle(path: usize, name: &str) -> usize {
    if path == 0 {
        return 0;
    }
    let Ok(c) = CString::new(name) else {
        return 0;
    };
    let mut found = std::ptr::null_mut();
    // SAFETY: `path` is a live `FSPath` handle and `c` is NUL-terminated.
    let r = unsafe { path_find_file_status(path as *mut c_void, &c, &mut found) };
    if r != status::OK {
        return 0;
    }
    found as usize
}

/// Safe handle wrapper for `delete_found_file` (`file == 0` is a no-op).
pub fn delete_found_file_handle(file: usize) {
    if file != 0 {
        // SAFETY: `file` is a live `FSFileSpec` handle from `path_find_file_handle`.
        unsafe { delete_found_file(file as *mut c_void) };
    }
}

/// The search path.
#[derive(Default)]
pub struct EeFsPath {
    #[allow(clippy::vec_box)] // boxed so archive addresses remain stable across Vec reallocations
    archives: Vec<Box<EeFsArchiveObj>>,
    directories: Vec<TempSpec>,
}

impl EeFsPath {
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
        if result == status::OK {
            if let Some(member) = member {
                let mut lowered = crate::ustring::OwnedUString::from_bytes(name.bytes());
                lowered.change_case(false);
                *out_file = new_archive_member(&self.archives[archive], &lowered, member);
            } else {
                *out_file = rust_spec_new(&file.0);
            }
        }
        result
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
    pub fn list_into(&self, pattern: &CStr, out: &mut EeFsNameList) -> i32 {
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
pub struct EeFsNameList {
    names: Vec<CString>,
}

impl EeFsNameList {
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
        let data = EeFsPath::startup_directory_path(br"data\");
        let civs = EeFsPath::startup_directory_path(br"Users\default\Civilizations\");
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
        let mut p = EeFsPath::default();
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
        let mut l = EeFsNameList::new();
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

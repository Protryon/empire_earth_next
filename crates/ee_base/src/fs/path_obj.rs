//! `FSPath` whole in Rust (LLE round 9): the search path's archives and directories in order, their adding and
//! removing, and every search ([`path_find`], [`path_list_directories`]). The C++ class keeps its vtable and
//! reference count (`UReferenceCounter`) and one member, this object; the archives and directories are C++ objects
//! (`FSArchive`, `FSFileSpec`: `GetArchive` hands out a reference to one) that the C++ calls table creates and
//! deletes, each call one statement ([`EeFsPathCalls`]); everything else on them is Rust already (their records).
//!
//! The original kept two `std::vector`s of the objects by value; this keeps them by pointer, in the same order. A
//! vector's insert or erase copied the objects it moved (closed archives, closed specs): the end states are the same.

use std::ffi::{c_char, c_long, c_ulong, c_void};

use crate::fs::archive_obj::{
    ee_fs_arch_assign, ee_fs_arch_close, ee_fs_arch_finish, ee_fs_arch_init, ee_fs_arch_name_member, ee_fs_arch_open,
    EeFsArchiveObj,
};
use crate::fs::ffi::{ee_fs_archive_list, ee_fs_mem_finish};
use crate::fs::memfile::EeFsMemFile;
use crate::fs::path::{path_find, path_list_directories, EeFsPathNameSink};
use crate::fs::spec::{
    ee_fs_spec_assign, ee_fs_spec_init, EeFsMemFileObj, EeFsSpec, EeFsString, TempSpec, EE_FS_KIND_MEMORY,
};
use crate::fs::status;
use crate::ustring::{
    ee_ustring_change_case, ee_ustring_compare, ee_ustring_init_copy, ee_ustring_init_text, ee_ustring_new,
    ee_ustring_startup_path,
};

unsafe fn rust_archive_new(archive: *const EeFsArchiveObj) -> *mut EeFsArchiveObj {
    let mut spec = TempSpec::new().into_inner();
    // SAFETY: startup path pointers are live 'static strings
    unsafe {
        ee_fs_spec_init(&mut spec, ee_ustring_startup_path(false), ee_ustring_startup_path(true));
    }
    let obj = Box::into_raw(Box::new(EeFsArchiveObj {
        archive_file: spec,
        table: std::ptr::null_mut(),
        mapping: std::ptr::null_mut(),
        view: std::ptr::null(),
        view_length: 0,
    }));
    // SAFETY: freshly allocated archive and live source archive
    unsafe {
        ee_fs_arch_init(obj);
        ee_fs_arch_assign(obj, archive);
    }
    obj
}

unsafe fn rust_archive_delete(archive: *mut EeFsArchiveObj) {
    if archive.is_null() {
        return;
    }
    // SAFETY: allocated by rust_archive_new
    unsafe {
        ee_fs_arch_finish(archive);
        let obj = *Box::from_raw(archive);
        drop(TempSpec(obj.archive_file));
    }
}

unsafe fn rust_spec_new(spec: *const EeFsSpec) -> *mut EeFsSpec {
    // SAFETY: live source spec
    Box::into_raw(Box::new(unsafe { TempSpec::copy_of(spec) }.into_inner()))
}

unsafe fn rust_spec_delete(spec: *mut EeFsSpec) {
    if spec.is_null() {
        return;
    }
    // SAFETY: allocated by rust_spec_new or rust_memory_file_new
    unsafe {
        if (*spec).kind == EE_FS_KIND_MEMORY {
            let EeFsMemFileObj { mut spec, mut temporary_file_name, state, owns_state } =
                *Box::from_raw(spec as *mut EeFsMemFileObj);
            ee_fs_mem_finish(state, owns_state, &mut spec.stream, &temporary_file_name);
            temporary_file_name.free();
            drop(TempSpec(spec));
        } else {
            drop(TempSpec(*Box::from_raw(spec)));
        }
    }
}

fn rust_memory_file_new(member: *mut EeFsMemFile) -> *mut EeFsSpec {
    let mut spec = TempSpec::new().into_inner();
    // SAFETY: startup path pointers are live 'static strings
    unsafe {
        ee_fs_spec_init(&mut spec, ee_ustring_startup_path(false), ee_ustring_startup_path(true));
    }
    spec.kind = EE_FS_KIND_MEMORY;
    let temporary_file_name = EeFsString { rec: ee_ustring_new() };
    Box::into_raw(Box::new(EeFsMemFileObj { spec, temporary_file_name, state: member, owns_state: true }))
        as *mut EeFsSpec
}

/// An `FSPath` object (lle/FSPath.h): `UReferenceCounter`'s vtable pointer and count, then its Rust path.
#[repr(C)]
struct PathObj {
    vtable: *const c_void,
    count: c_ulong,
    rust: *mut EeFsPath,
}

// ---- the sound manager's calls on its C++ path (LLE/UI round 7: were File System.cpp's ee_soundcpp_* shims)

/// `path->Reference()`.
///
/// # Safety
/// `path` is a live `FSPath`.
pub unsafe fn path_reference(path: *mut c_void) {
    // SAFETY: the function's contract
    unsafe { (*(path as *mut PathObj)).count += 1 };
}

/// `path->Dereference()`: the last reference deletes the path by its kind (a C++-made `FSPath` or a Rust-made one,
/// [`path_object_new`]).
///
/// # Safety
/// `path` is a live `FSPath`, not used again if this was its last reference.
pub unsafe fn path_dereference(path: *mut c_void) {
    // SAFETY: the function's contract
    unsafe { crate::util::refcount::release(path) }
}

/// `new FSPath` made in Rust (LLE/UI round 13): the counted object (`UReferenceCounter`'s kind word and count, then
/// its Rust path, as lle/FSPath.h's class) over the C++ calls table every path has; one reference. Its last
/// `Dereference` frees it by its kind ([`EeRefKind::FsPathRust`](crate::util::refcount::EeRefKind)). A path was
/// made in C++ before (the data path: the table).
pub fn path_object_new() -> *mut c_void {
    unsafe extern "C" fn delete(object: *mut c_void) {
        // SAFETY: a Rust-made path object whose last reference went
        unsafe {
            let o = Box::from_raw(object as *mut PathObj);
            drop(Box::from_raw(o.rust));
        }
    }
    // SAFETY: the deletion frees exactly this kind's objects
    let kind = unsafe { crate::util::refcount::ee_ref_kind(crate::util::refcount::EeRefKind::FsPathRust, delete) };
    let rust = Box::into_raw(Box::<EeFsPath>::default());
    Box::into_raw(Box::new(PathObj { vtable: kind as *const c_void, count: 1, rust })) as *mut c_void
}

/// `new FSFileSpec` (a copy of a fresh spec: the startup volume and directory, no file, closed).
pub fn spec_object_new() -> *mut EeFsSpec {
    // SAFETY: startup path pointers are live 'static strings; a temporary record initialised as FSFileSpec() does
    unsafe {
        let mut fresh = TempSpec::new();
        crate::fs::spec::ee_fs_basic_init(&mut fresh.0);
        ee_fs_spec_init(&mut fresh.0, ee_ustring_startup_path(false), ee_ustring_startup_path(true));
        rust_spec_new(&fresh.0)
    }
}

/// `path->FindFile(UString(name), theFileSpec)`: the spec, or NULL when the search failed (a spec the path returned
/// with an error leaks, as before).
///
/// # Safety
/// `path` is a live `FSPath`, `name` a C string.
pub unsafe fn path_find_file(path: *mut c_void, name: *const c_char) -> *mut c_void {
    // SAFETY: the function's contract
    unsafe {
        let mut n = EeFsString::blank();
        ee_ustring_init_text(n.us(), name);
        let mut found: *mut EeFsSpec = std::ptr::null_mut();
        let r = ee_fs_path_find_file((*(path as *mut PathObj)).rust, &n, &mut found, std::ptr::null_mut());
        n.free();
        if r != status::OK as c_long {
            return std::ptr::null_mut();
        }
        found as *mut c_void
    }
}

/// `path->FindFile(UString(name), outFile)`: the search's status, the spec (or what the search left) in `out`.
///
/// # Safety
/// `path` is a live `FSPath`, `name` a C string.
pub unsafe fn path_find_file_status(path: *mut c_void, name: *const c_char, out: &mut *mut c_void) -> c_long {
    // SAFETY: the function's contract
    unsafe {
        let mut n = EeFsString::blank();
        ee_ustring_init_text(n.us(), name);
        let mut found = *out as *mut EeFsSpec;
        let r = ee_fs_path_find_file((*(path as *mut PathObj)).rust, &n, &mut found, std::ptr::null_mut());
        n.free();
        *out = found as *mut c_void;
        r
    }
}

/// `new FSMemoryFile(member, true)` as its `FSFileSpec`.
///
/// # Safety
/// `member` is a live memory file nothing else owns.
pub unsafe fn new_memory_file(member: *mut EeFsMemFile) -> *mut c_void {
    rust_memory_file_new(member) as *mut c_void
}

/// `path->FindFile(*name, *out)`: the search's status, `out` as the search left it.
///
/// # Safety
/// `path` is a live `FSPath`, `name` a live `UString`, `out` writable.
pub unsafe fn path_find_status(path: *mut c_void, name: *const EeFsString, out: *mut *mut EeFsSpec) -> c_long {
    // SAFETY: the function's contract
    unsafe { ee_fs_path_find_file((*(path as *mut PathObj)).rust, name, out, std::ptr::null_mut()) }
}

/// `delete static_cast<FSFileSpec*>(file)` of a file [`path_find_file`] found (a memory file too).
///
/// # Safety
/// `file` is a live `FSFileSpec` the caller owns.
pub unsafe fn delete_found_file(file: *mut c_void) {
    // SAFETY: the function's contract
    unsafe { rust_spec_delete(file as *mut EeFsSpec) };
}

/// Safe handle wrapper for `path_reference` (`path == 0` is a no-op).
pub fn path_reference_handle(path: usize) {
    if path != 0 {
        // SAFETY: `path` is a live `FSPath` handle.
        unsafe { path_reference(path as *mut c_void) };
    }
}

/// Safe handle wrapper for `path_dereference` (`path == 0` is a no-op).
pub fn path_dereference_handle(path: usize) {
    if path != 0 {
        // SAFETY: `path` is a live `FSPath` handle.
        unsafe { path_dereference(path as *mut c_void) };
    }
}

/// Safe handle wrapper for `path_find_file`. Returns 0 when not found or `path == 0`.
pub fn path_find_file_handle(path: usize, name: &str) -> usize {
    if path == 0 {
        return 0;
    }
    let Ok(c) = std::ffi::CString::new(name) else {
        return 0;
    };
    // SAFETY: `path` is a live `FSPath` handle and `c` is NUL-terminated.
    unsafe { path_find_file(path as *mut c_void, c.as_ptr()) as usize }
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
    archives: Vec<*mut EeFsArchiveObj>,
    directories: Vec<*mut EeFsSpec>,
}

impl Drop for EeFsPath {
    fn drop(&mut self) {
        self.clear();
    }
}

impl EeFsPath {
    /// `AddArchive(inArchive, inAppend)`: every archive closed, a copy added last (`append`) or first, every archive
    /// opened again.
    ///
    /// # Safety
    /// `archive` is a live archive record.
    pub unsafe fn add_archive(&mut self, archive: *const EeFsArchiveObj, append: bool) {
        for &a in &self.archives {
            // SAFETY: a live archive of this path
            unsafe { ee_fs_arch_close(a) };
        }
        // SAFETY: the caller's contract
        let copy = unsafe { rust_archive_new(archive) };
        if append {
            self.archives.push(copy);
        } else {
            self.archives.insert(0, copy);
        }
        for &a in &self.archives {
            // SAFETY: as above
            unsafe { ee_fs_arch_open(a) };
        }
    }

    /// `AddDirectory(inDirectory, inAppend)`: a copy added last or first.
    ///
    /// # Safety
    /// `directory` is a live spec record.
    pub unsafe fn add_directory(&mut self, directory: *const EeFsSpec, append: bool) {
        // SAFETY: the caller's contract
        let copy = unsafe { rust_spec_new(directory) };
        if append {
            self.directories.push(copy);
        } else {
            self.directories.insert(0, copy);
        }
    }

    /// The archives and directories deleted.
    fn clear(&mut self) {
        for a in self.archives.drain(..) {
            // SAFETY: an archive this path made
            unsafe { rust_archive_delete(a) };
        }
        for d in self.directories.drain(..) {
            // SAFETY: a spec this path made
            unsafe { rust_spec_delete(d) };
        }
    }

    /// `FindFile(inName, outFile, outDirectory)`: the directories first, then the archives; a new `FSFileSpec` (or a
    /// memory file named after its archive) in `*out_file`; kErrorNotFound when neither has it.
    ///
    /// # Safety
    /// `name` is a live `UString` record, `out_directory` a live spec record.
    pub unsafe fn find_file(
        &self,
        name: *const EeFsString,
        out_file: &mut *mut EeFsSpec,
        out_directory: *mut EeFsSpec,
    ) -> c_long {
        let mut file = self.new_spec();
        let mut member: *mut EeFsMemFile = std::ptr::null_mut();
        let mut archive = 0usize;
        // SAFETY: the caller's contract; the lists hold live records; startup paths are live 'static strings
        let result = unsafe {
            path_find(
                &self.directories,
                &self.archives,
                name,
                &mut file.0,
                out_directory,
                &mut member,
                &mut archive,
                ee_ustring_startup_path(false),
                ee_ustring_startup_path(true),
            )
        };
        if result == status::OK as c_long {
            if !member.is_null() {
                // SAFETY: the member found; the archive it came from; a lower-cased copy of the name
                unsafe {
                    let memory_file = rust_memory_file_new(member);
                    let mut lowered = EeFsString::blank();
                    ee_ustring_init_copy(lowered.us(), (*name).usc());
                    ee_ustring_change_case(lowered.us(), false);
                    ee_fs_arch_name_member(self.archives[archive], memory_file, &lowered);
                    lowered.free();
                    *out_file = memory_file;
                }
            } else {
                // SAFETY: the spec found
                *out_file = unsafe { rust_spec_new(&file.0) };
            }
        }
        result
    }

    /// A local `FSFileSpec()` (the startup volume and directory).
    fn new_spec(&self) -> TempSpec {
        let mut spec = TempSpec::new();
        // SAFETY: the startup strings are live 'static strings
        unsafe { ee_fs_spec_init(&mut spec.0, ee_ustring_startup_path(false), ee_ustring_startup_path(true)) };
        spec
    }

    /// `FindFile(inName)`: whether the path has the file (the found file deleted).
    ///
    /// # Safety
    /// `name` is a live `UString` record.
    pub unsafe fn has_file(&self, name: *const EeFsString) -> c_long {
        let mut directory = self.new_spec();
        let mut found = std::ptr::null_mut();
        // SAFETY: the caller's contract
        unsafe {
            let result = self.find_file(name, &mut found, &mut directory.0);
            if result == status::OK as c_long {
                rust_spec_delete(found);
            }
            result
        }
    }

    /// `GetFileArchiveStatus(inName, outArchived)`: false when the path lacks the file; else whether it was found in
    /// an archive (its volume, directory and file differ from the directory's it was found in).
    ///
    /// # Safety
    /// `name` is a live `UString` record.
    pub unsafe fn archive_status(&self, name: *const EeFsString, archived: &mut bool) -> bool {
        let mut directory = self.new_spec();
        let mut found = std::ptr::null_mut();
        // SAFETY: the caller's contract
        unsafe {
            if self.find_file(name, &mut found, &mut directory.0) != status::OK as c_long {
                return false;
            }
            let d = &directory.0;
            let f = &*found;
            *archived = !(ee_ustring_compare(f.volume.string(), d.volume.string()) == 0
                && ee_ustring_compare(f.directory.string(), d.directory.string()) == 0
                && ee_ustring_compare(f.file.string(), d.file.string()) == 0);
            rust_spec_delete(found);
            true
        }
    }

    /// `ListFiles`' searches into `sink` (the list already cleared): every archive's matching members, then the
    /// files of each directory; the directories' last search result (the archives' when there is no directory).
    ///
    /// # Safety
    /// `pattern` is a C string; `sink` takes `context`.
    unsafe fn list_into(&self, pattern: *const c_char, sink: EeFsPathNameSink, context: *mut c_void) -> c_long {
        // SAFETY: the caller's contract; the lists hold live records
        unsafe {
            let mut result = status::OK as c_long;
            for &a in &self.archives {
                ee_fs_archive_list((*a).table, pattern, sink, context);
                result = status::OK as c_long;
            }
            path_list_directories(
                &self.directories,
                pattern,
                result,
                sink,
                context,
                ee_ustring_startup_path(false),
                ee_ustring_startup_path(true),
            )
        }
    }
}

/// `AddArchive(inArchive, inAppend)`.
///
/// # Safety
/// `p` is live, `archive` a live `FSArchive`.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_path_add_archive(p: *mut EeFsPath, archive: *const EeFsArchiveObj, append: bool) {
    // SAFETY: the caller's contract
    unsafe { (*p).add_archive(archive, append) };
}

/// `AddDirectory(inDirectory, inAppend)`.
///
/// # Safety
/// `p` is live, `directory` a live `FSFileSpec`.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_path_add_directory(p: *mut EeFsPath, directory: *const EeFsSpec, append: bool) {
    // SAFETY: the caller's contract
    unsafe { (*p).add_directory(directory, append) };
}

/// `FindFile(inName, outFile, outDirectory)` (`out_directory` null: a local one, `FindFile(inName, outFile)`).
///
/// # Safety
/// `p` is live, `name` a live `UString`, `out_file` writable, `out_directory` null or a live `FSFileSpec`.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_path_find_file(
    p: *const EeFsPath,
    name: *const EeFsString,
    out_file: *mut *mut EeFsSpec,
    out_directory: *mut EeFsSpec,
) -> c_long {
    // SAFETY: the caller's contract
    unsafe {
        if out_directory.is_null() {
            let mut directory = (*p).new_spec();
            return (*p).find_file(name, &mut *out_file, &mut directory.0);
        }
        (*p).find_file(name, &mut *out_file, out_directory)
    }
}

/// `FindFile(inName)` (`wide`: `inName` is a `UWideString`, searched as a `UString` of its bytes).
///
/// # Safety
/// `p` is live, `name` a live `UString` (or `UWideString`: its text).
#[no_mangle]
pub unsafe extern "C" fn ee_fs_path_has_file(p: *const EeFsPath, name: *const c_char) -> c_long {
    // SAFETY: the caller's contract
    unsafe {
        let mut text = EeFsString::blank();
        ee_ustring_init_text(text.us(), name);
        let result = (*p).has_file(&text);
        text.free();
        result
    }
}

/// `GetFileArchiveStatus(inName, outArchived)` (the name's text: `UString` or `UWideString`).
///
/// # Safety
/// `p` is live, `name` a C string, `archived` writable.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_path_archive_status(
    p: *const EeFsPath,
    name: *const c_char,
    archived: *mut bool,
) -> bool {
    // SAFETY: the caller's contract
    unsafe {
        let mut text = EeFsString::blank();
        ee_ustring_init_text(text.us(), name);
        let result = (*p).archive_status(&text, &mut *archived);
        text.free();
        result
    }
}

/// A list of file names in `std::set<UString>` order (`UString`'s `operator<`: [`ee_ustring_compare`]), each once:
/// what the screens' file lists (`ListFiles` into a `std::set<UString>`, then copied to a vector and read by index)
/// keep, as a Rust list (LLE/UI round 7). Zeroed, it is the empty list; [`EeFsNameList::clear`] frees it.
#[repr(C)]
#[derive(Debug)]
pub struct EeFsNameList {
    /// a `Box<Vec<CString>>`, or NULL while empty
    pub names: *mut c_void,
}

impl EeFsNameList {
    /// The names.
    pub fn names(&self) -> &[std::ffi::CString] {
        if self.names.is_null() {
            &[]
        } else {
            // SAFETY: the list's own box
            unsafe { &*(self.names as *const Vec<std::ffi::CString>) }
        }
    }
    /// `clear()` (the list freed).
    pub fn clear(&mut self) {
        if !self.names.is_null() {
            // SAFETY: the list's own box, freed once
            drop(unsafe { Box::from_raw(self.names as *mut Vec<std::ffi::CString>) });
            self.names = std::ptr::null_mut();
        }
    }
    /// `insert(UString(name))`: in order, unless it is there.
    pub fn insert(&mut self, name: &std::ffi::CStr) {
        if self.names.is_null() {
            self.names = Box::into_raw(Box::<Vec<std::ffi::CString>>::default()) as *mut c_void;
        }
        // SAFETY: the list's own box
        let v = unsafe { &mut *(self.names as *mut Vec<std::ffi::CString>) };
        // SAFETY: C strings
        let at = v.binary_search_by(|n| unsafe { ee_ustring_compare(n.as_ptr(), name.as_ptr()) }.cmp(&0));
        if let Err(i) = at {
            v.insert(i, name.to_owned());
        }
    }
}

unsafe extern "C" fn name_list_insert(list: *mut c_void, name: *const c_char) {
    // SAFETY: the list handed to the search, a C string
    unsafe { (*(list as *mut EeFsNameList)).insert(std::ffi::CStr::from_ptr(name)) }
}

/// `path->ListFiles(pattern, out)` on a C++ `FSPath*` into a Rust list (cleared first).
///
/// # Safety
/// `path` is a live C++ `FSPath`, `pattern` a C string.
pub unsafe fn list_names_of(path: *const c_void, pattern: *const c_char, out: &mut EeFsNameList) -> c_long {
    out.clear();
    // SAFETY: the caller's contract: the object's Rust path
    unsafe {
        (*(*(path as *const PathObj)).rust).list_into(
            pattern,
            name_list_insert,
            out as *mut EeFsNameList as *mut c_void,
        )
    }
}

/// `GetArchive(inIndex)`: the archive (null past the end).
///
/// # Safety
/// `p` is live.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_path_archive(p: *const EeFsPath, index: c_ulong) -> *mut EeFsArchiveObj {
    // SAFETY: the caller's contract
    let p = unsafe { &*p };
    p.archives.get(index as usize).copied().unwrap_or(std::ptr::null_mut())
}

/// `GetArchive(inIndex, outArchive)` / `GetDirectory(inIndex, outDirectory)` (`directory`): the item assigned to
/// `out`; kErrorBeyondEnd past the end.
///
/// # Safety
/// `p` is live; `out` a live `FSArchive` (or `FSFileSpec` for a directory).
#[no_mangle]
pub unsafe extern "C" fn ee_fs_path_get(
    p: *const EeFsPath,
    directory: bool,
    index: c_ulong,
    out: *mut c_void,
) -> c_long {
    // SAFETY: the caller's contract
    unsafe {
        let p = &*p;
        if directory {
            match p.directories.get(index as usize) {
                Some(&d) => ee_fs_spec_assign(out.cast(), d),
                None => return status::BEYOND_END as c_long,
            }
        } else {
            match p.archives.get(index as usize) {
                Some(&a) => ee_fs_arch_assign(out.cast(), a),
                None => return status::BEYOND_END as c_long,
            }
        }
        status::OK as c_long
    }
}

/// `GetArchiveCount()` / `GetDirectoryCount()` (`directory`).
///
/// # Safety
/// `p` is live.
#[no_mangle]
pub unsafe extern "C" fn ee_fs_path_count(p: *const EeFsPath, directory: bool) -> c_ulong {
    // SAFETY: the caller's contract
    let p = unsafe { &*p };
    (if directory { p.directories.len() } else { p.archives.len() }) as c_ulong
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::archive_obj::{ee_fs_arch_finish, ee_fs_arch_init};

    /// An `FSArchive()` record: its file spec, then the archive's own fields.
    fn new_archive() -> EeFsArchiveObj {
        let mut a = EeFsArchiveObj {
            archive_file: TempSpec::new().into_inner(),
            table: std::ptr::null_mut(),
            mapping: std::ptr::null_mut(),
            view: std::ptr::null(),
            view_length: 0,
        };
        unsafe { ee_fs_arch_init(&mut a) };
        a
    }
    /// `~FSArchive`: the archive's fields, then its file spec.
    unsafe fn free_archive(mut a: EeFsArchiveObj) {
        unsafe {
            ee_fs_arch_finish(&mut a);
            drop(TempSpec(a.archive_file));
        }
    }

    fn spec(file: &std::ffi::CStr) -> TempSpec {
        let mut s = TempSpec::new();
        unsafe { ee_ustring_init_text(s.0.file.us(), file.as_ptr()) };
        s
    }

    #[test]
    fn directories_and_archives_keep_their_order_and_owners() {
        let mut p = EeFsPath::default();
        unsafe {
            let (a, b, c) = (spec(c"a"), spec(c"b"), spec(c"c"));
            ee_fs_path_add_directory(&mut p, &a.0, true);
            ee_fs_path_add_directory(&mut p, &b.0, true);
            ee_fs_path_add_directory(&mut p, &c.0, false);
            assert_eq!(ee_fs_path_count(&p, true), 3);
            let mut out = spec(c"");
            assert_eq!(ee_fs_path_get(&p, true, 0, &mut out.0 as *mut EeFsSpec as *mut c_void), 0);
            assert_eq!(out.0.file.bytes(), b"c");
            assert_eq!(
                ee_fs_path_get(&p, true, 3, &mut out.0 as *mut EeFsSpec as *mut c_void),
                status::BEYOND_END as c_long
            );
            // an archive (never opened: no file) is copied in and deleted with the path
            let archive = new_archive();
            ee_fs_path_add_archive(&mut p, &archive, true);
            assert_eq!(ee_fs_path_count(&p, false), 1);
            assert!(!ee_fs_path_archive(&p, 0).is_null());
            assert!(ee_fs_path_archive(&p, 1).is_null());
            free_archive(archive);
        }
    }

    #[test]
    fn a_name_list_keeps_the_sets_order_once_each() {
        let mut l = EeFsNameList { names: std::ptr::null_mut() };
        assert!(l.names().is_empty());
        for n in [c"b.cpn", c"A.cpn", c"a.cpn", c"b.cpn"] {
            l.insert(n);
        }
        let got: Vec<&[u8]> = l.names().iter().map(|n| n.as_bytes()).collect();
        assert_eq!(got, [&b"A.cpn"[..], b"a.cpn", b"b.cpn"]);
        l.clear();
        assert!(l.names.is_null());
    }
}

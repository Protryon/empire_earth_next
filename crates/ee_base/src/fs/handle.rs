//! File handles: the number a file is passed by where the game still passes files as numbers (record fields, host
//! operations' arguments, the simulation's save contexts).
//!
//! A handle is only a name. The files it names are kept in one process-wide table: a file the table owns
//! ([`FileHandle::own`], freed by [`FileHandle::free`]) or a file lent to it for a scope ([`FileHandle::lend`]).
//! Every use looks the handle up ([`FileHandle::with`]), so a stale or made-up number finds no file (and panics) where
//! it used to be an address. A handle's number is the file's address, as the game's records have always held it.
//!
//! A file is used through one handle use at a time: a use nested in another use of the same file on the same thread
//! panics (the inner one would alias the outer `&mut`); a use from another thread waits for the first to end, and so
//! does the end of a loan and the freeing of an owned file. The typed reads and writes ([`FsFile`], [`FsWrite`]) each
//! look the handle up for one call, so code that only passes the handle on never nests.

use std::collections::BTreeMap;
use std::ptr::NonNull;
use std::sync::{Condvar, Mutex, MutexGuard};
use std::thread::{self, ThreadId};

use crate::fs::file::{FsFile, FsWrite, TextDecoding};
use crate::fs::game_file::GameFile;
use crate::fs::spec::{EeFsSpec, MemoryFile, TempSpec};

/// A file's number (0: no file). `Copy`: passing it on never moves the file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FileHandle(usize);

/// One file in the table.
struct Slot {
    file: NonNull<GameFile>,
    /// The table owns the file (a leaked `Box<TempSpec>`); otherwise it is lent for a scope.
    owned: bool,
    /// The thread whose use is in progress.
    user: Option<ThreadId>,
}

// SAFETY: a slot is a pointer to a file that only one thread uses at a time (`user`); the file owns its names, its
// memory contents and its OS handles outright (as `FsPath`'s specs, which are `Send` for the same reason)
unsafe impl Send for Slot {}

impl Drop for Slot {
    fn drop(&mut self) {
        if self.owned {
            // SAFETY: an owned slot's file is a `Box<TempSpec>` leaked by `FileHandle::own` (`TempSpec` and
            // `GameFile` are both `repr(transparent)` over `EeFsSpec`), dropped only here, with its slot
            drop(unsafe { Box::from_raw(self.file.as_ptr().cast::<TempSpec>()) });
        }
    }
}

/// The files by number; a number lent again inside a use of itself stacks (the innermost is used).
type Table = BTreeMap<usize, Vec<Slot>>;

static FILES: Mutex<Table> = Mutex::new(BTreeMap::new());
/// Signalled whenever a use ends, for a thread waiting on a file another thread is using.
static IDLE: Condvar = Condvar::new();

fn table() -> MutexGuard<'static, Table> {
    FILES.lock().unwrap_or_else(|e| e.into_inner())
}

/// Waits until no other thread uses the file `raw` names; panics when this thread does. Returns the table, locked.
fn idle_table(raw: usize, what: &str) -> MutexGuard<'static, Table> {
    let me = thread::current().id();
    let mut files = table();
    loop {
        match files.get(&raw).and_then(|stack| stack.last()).and_then(|slot| slot.user) {
            Some(user) if user == me => panic!("file handle {raw:#x} {what} inside its own use"),
            Some(_) => files = IDLE.wait(files).unwrap_or_else(|e| e.into_inner()),
            None => return files,
        }
    }
}

/// Marks a slot idle again however its use ends.
struct Use(usize);

impl Drop for Use {
    fn drop(&mut self) {
        if let Some(slot) = table().get_mut(&self.0).and_then(|stack| stack.last_mut()) {
            slot.user = None;
        }
        IDLE.notify_all();
    }
}

/// Takes a lent file out of the table when its scope ends (after any other thread's use of it).
struct Loan(usize);

impl Drop for Loan {
    fn drop(&mut self) {
        let mut files = idle_table(self.0, "unlent");
        if let Some(stack) = files.get_mut(&self.0) {
            let slot = stack.pop();
            debug_assert!(slot.as_ref().is_some_and(|s| !s.owned), "a lent file's slot");
            if stack.is_empty() {
                files.remove(&self.0);
            }
        }
    }
}

impl FileHandle {
    /// No file.
    pub const NULL: FileHandle = FileHandle(0);

    /// The handle a number names (a record field, an operation's argument). Any number is accepted: one that names
    /// no live file fails every use.
    pub const fn from_raw(raw: usize) -> FileHandle {
        FileHandle(raw)
    }

    /// The number, to store or pass on.
    pub const fn raw(self) -> usize {
        self.0
    }

    pub const fn is_null(self) -> bool {
        self.0 == 0
    }

    /// The table takes the file and names it.
    pub fn own(file: TempSpec) -> FileHandle {
        let file = NonNull::from(Box::leak(Box::new(file))).cast::<GameFile>();
        let raw = file.as_ptr().addr();
        table().entry(raw).or_default().push(Slot { file, owned: true, user: None });
        FileHandle(raw)
    }

    /// The table takes the memory file and names it.
    pub fn own_memory(file: MemoryFile) -> FileHandle {
        Self::own(file.into_spec())
    }

    /// Gives `body` a handle on `file`, valid until `body` returns.
    pub fn lend<R>(file: &mut GameFile, body: impl FnOnce(FileHandle) -> R) -> R {
        let file = NonNull::from(file);
        let raw = file.as_ptr().addr();
        table().entry(raw).or_default().push(Slot { file, owned: false, user: None });
        let _loan = Loan(raw);
        body(FileHandle(raw))
    }

    /// [`FileHandle::lend`] of a spec.
    pub fn lend_spec<R>(spec: &mut EeFsSpec, body: impl FnOnce(FileHandle) -> R) -> R {
        Self::lend(GameFile::of_spec(spec), body)
    }

    /// [`FileHandle::lend`] of a memory file.
    pub fn lend_memory<R>(file: &mut MemoryFile, body: impl FnOnce(FileHandle) -> R) -> R {
        Self::lend(GameFile::of_memory(file), body)
    }

    /// Whether the handle names a live file.
    pub fn is_live(self) -> bool {
        table().get(&self.0).is_some_and(|stack| !stack.is_empty())
    }

    /// Whether the handle names a memory file.
    pub fn is_memory(self) -> bool {
        self.try_with(|f| f.spec().is_memory()).unwrap_or(false)
    }

    /// Runs `body` on the file, or None when the handle names no live file.
    ///
    /// # Panics
    /// When this thread is already using the file (a use nested in another use of the same file).
    pub fn try_with<R>(self, body: impl FnOnce(&mut GameFile) -> R) -> Option<R> {
        let file = {
            let mut files = idle_table(self.0, "used");
            let slot = files.get_mut(&self.0)?.last_mut()?;
            slot.user = Some(thread::current().id());
            slot.file
        };
        let _use = Use(self.0);
        // SAFETY: the slot's file is live (an owned file until it is freed, a lent file until its loan ends, both of
        // which wait for this use to end) and reached only through this use while the slot names its user
        Some(body(unsafe { &mut *file.as_ptr() }))
    }

    /// Runs `body` on the file.
    ///
    /// # Panics
    /// When the handle names no live file, or this thread is already using it.
    pub fn with<R>(self, body: impl FnOnce(&mut GameFile) -> R) -> R {
        self.try_with(body).unwrap_or_else(|| panic!("file handle {:#x} names no live file", self.0))
    }

    /// Takes an owned file back out of the table (None: the handle names no file the table owns).
    ///
    /// # Panics
    /// When this thread is using the file.
    pub fn release(self) -> Option<TempSpec> {
        let mut files = idle_table(self.0, "freed");
        let stack = files.get_mut(&self.0)?;
        if !stack.last()?.owned {
            return None;
        }
        let mut slot = stack.pop()?;
        if stack.is_empty() {
            files.remove(&self.0);
        }
        slot.owned = false;
        // SAFETY: an owned slot's file is a leaked `Box<TempSpec>` (`FileHandle::own`), taken back once
        Some(*unsafe { Box::from_raw(slot.file.as_ptr().cast::<TempSpec>()) })
    }

    /// Frees an owned file (`delete file`; a handle that names no owned file: nothing).
    pub fn free(self) {
        drop(self.release());
    }

    /// `GetIsOpen()`.
    pub fn is_open(self) -> bool {
        self.with(|f| f.is_open())
    }

    /// `Open(access)`.
    pub fn open(self, access: u32) -> i32 {
        self.with(|f| f.open(access))
    }

    /// `Close()`.
    pub fn close(self) -> i32 {
        self.with(|f| f.close())
    }

    /// `Create()`.
    pub fn create(self) -> i32 {
        self.with(|f| f.create())
    }

    /// `Delete()`.
    pub fn delete(self) -> i32 {
        self.with(|f| f.delete())
    }

    /// `GetLength(out)`.
    pub fn length(self, out: &mut u32) -> i32 {
        self.with(|f| f.length(out))
    }

    /// `GetPosition(out)`.
    pub fn position(self, out: &mut i32) -> i32 {
        self.with(|f| f.position(out))
    }

    /// `SetPosition(offset, origin, extend)`.
    pub fn set_position(self, offset: i32, origin: u32, extend: bool) -> i32 {
        self.with(|f| f.set_position(offset, origin, extend))
    }

    /// `Read(char*, length, read)`: the status and the count.
    pub fn read_text(self, out: &mut [u8]) -> (i32, u32) {
        self.with(|f| f.read_text(out))
    }

    /// `Write(const char*, length, written)`: the status and the count.
    pub fn write_text(self, data: &[u8]) -> (i32, u32) {
        self.with(|f| f.write_text(data))
    }

    /// `GetFile()`'s bytes.
    pub fn file_name(self) -> Vec<u8> {
        self.with(|f| f.file_name_bytes().to_vec())
    }
}

impl FsFile for FileHandle {
    fn text_decoding(&self) -> TextDecoding {
        self.with(|f| f.text_decoding())
    }
    fn read_u32(&mut self, value: &mut u32) -> i32 {
        self.with(|f| f.read_u32(value))
    }
    fn read_bytes(&mut self, out: &mut [u8]) -> (i32, u32) {
        self.with(|f| FsFile::read_bytes(f, out))
    }
    fn read_text(&mut self, out: &mut [u8]) -> (i32, u32) {
        self.with(|f| f.read_text(out))
    }
    fn is_open(&self) -> bool {
        self.with(|f| f.is_open())
    }
    fn read_value(&mut self, out: &mut [u8]) -> i32 {
        self.with(|f| f.read_value(out))
    }
}

impl FsWrite for FileHandle {
    fn write_u32(&mut self, value: u32) -> i32 {
        self.with(|f| f.write_u32(value))
    }
    fn write_bytes(&mut self, data: &[u8]) -> (i32, u32) {
        self.with(|f| FsWrite::write_bytes(f, data))
    }
    fn write_text(&mut self, data: &[u8]) -> (i32, u32) {
        self.with(|f| f.write_text(data))
    }
    fn write_value(&mut self, data: &[u8]) -> i32 {
        self.with(|f| f.write_value(data))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::EeFsMemFile;

    fn memory() -> MemoryFile {
        MemoryFile::new(EeFsMemFile::new(16, true, 1))
    }

    #[test]
    fn an_owned_file_is_used_by_its_handle_until_freed() {
        let mut h = FileHandle::own_memory(memory());
        assert!(h.is_live() && h.is_memory());
        assert_eq!(h.write_i32(7), 0);
        assert_eq!(h.set_position(0, 0, false), 0);
        let mut v = 0;
        assert_eq!(h.read_i32(&mut v), 0);
        assert_eq!(v, 7);
        h.free();
        assert!(!h.is_live());
        assert!(h.try_with(|_| ()).is_none());
        h.free();
    }

    #[test]
    fn a_lent_file_is_named_only_inside_its_scope() {
        let mut file = memory();
        let h = FileHandle::lend_memory(&mut file, |mut h| {
            assert_eq!(h.write_u32(5), 0);
            assert!(h.release().is_none(), "a lent file is not the table's to free");
            h
        });
        assert!(!h.is_live());
        assert_eq!(file.state().contents(), &5u32.to_le_bytes());
    }

    #[test]
    fn a_file_lent_again_inside_its_own_use_is_the_inner_loan() {
        let h = FileHandle::own_memory(memory());
        h.with(|f| {
            FileHandle::lend(f, |mut inner| {
                assert_eq!(inner, h);
                assert_eq!(inner.write_u8(1), 0);
            })
        });
        let mut length = 0;
        assert_eq!(h.length(&mut length), 0);
        assert_eq!(length, 1);
        h.free();
    }

    #[test]
    fn a_use_from_another_thread_waits_for_this_one() {
        let mut file = memory();
        let contents = FileHandle::lend_memory(&mut file, |h| {
            let worker = h.with(|f| {
                let worker = std::thread::spawn(move || FsWrite::write_u8(&mut { h }, 2));
                std::thread::sleep(std::time::Duration::from_millis(20));
                assert_eq!(FsWrite::write_u8(f, 1), 0);
                worker
            });
            assert_eq!(worker.join().unwrap(), 0);
            h.with(|f| f.as_memory().unwrap().state().contents().to_vec())
        });
        assert_eq!(contents, [1, 2]);
        let owned = FileHandle::own_memory(memory());
        std::thread::spawn(move || assert_eq!(FsWrite::write_u8(&mut { owned }, 7), 0)).join().unwrap();
        let mut length = 0;
        assert_eq!(owned.length(&mut length), 0);
        assert_eq!(length, 1);
        owned.free();
    }

    #[test]
    #[should_panic(expected = "inside its own use")]
    fn a_nested_use_of_the_same_file_panics() {
        let h = FileHandle::own_memory(memory());
        h.with(|_| h.with(|_| ()));
    }

    #[test]
    #[should_panic(expected = "names no live file")]
    fn a_made_up_number_names_no_file() {
        FileHandle::from_raw(0x1234).is_open();
    }
}

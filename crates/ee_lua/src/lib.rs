//! Lua 5.5 VM ownership, stack operations and native callback entry.
//! The state and allocator userdata are private. Only a live VM or a registered
//! callback can lend a stack. A VM may move between threads while idle.
#![allow(non_camel_case_types)]
mod allocator;
mod ffi;
pub mod limits;
pub mod sort;
mod stack;

use allocator::lua_allocate;
use ffi::*;
pub use ffi::{
    lua_Integer, lua_Number, lua_upvalueindex, LUA_ERRMEM, LUA_ERRSYNTAX, LUA_MASKCOUNT, LUA_NOREF, LUA_OK, LUA_REFNIL,
    LUA_REGISTRYINDEX, LUA_RIDX_GLOBALS, LUA_TBOOLEAN, LUA_TFUNCTION, LUA_TLIGHTUSERDATA, LUA_TNIL, LUA_TNUMBER,
    LUA_TSTRING, LUA_TTABLE, LUA_TTHREAD, LUA_TUSERDATA,
};
pub use stack::Scalar;
use std::{
    any::{Any, TypeId},
    ffi::{c_char, c_void, CStr},
    marker::PhantomData,
    ptr::{self, NonNull},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc,
    },
};

#[derive(Default)]
pub struct Memory {
    bytes: AtomicUsize,
    peak: AtomicUsize,
    limit: usize,
    failed: AtomicBool,
    /// The size of the last request that was refused and not granted since; 0 for none.
    refused: AtomicUsize,
}
impl Memory {
    pub fn used(&self) -> usize {
        self.bytes.load(Ordering::Relaxed)
    }
    pub fn peak(&self) -> usize {
        self.peak.load(Ordering::Relaxed)
    }
    /// Whether the job was refused memory for good.
    pub fn failed(&self) -> bool {
        self.failed.load(Ordering::Relaxed) || self.refused.load(Ordering::Relaxed) != 0
    }
}

struct Data {
    host: Box<dyn Any + Send>,
    memory: Arc<Memory>,
    // Copies survive a stack pop, a collection and reentrant callbacks.
    // Reset only through an exclusive borrow between protected jobs.
    strings: bumpalo::Bump,
    /// The bytes of `strings` since the job started.
    copied: std::cell::Cell<usize>,
    job: std::cell::Cell<Option<LentJob>>,
}

/// The type of what a protected call lends to the functions that Lua calls in it. The value may borrow (`Of<'a>`): the
/// functions see it for a lifetime they cannot name, and only while the call lasts.
pub trait JobType: 'static {
    type Of<'a>;
}
/// A job that borrows nothing.
struct Owned<T>(PhantomData<T>);
impl<T: 'static> JobType for Owned<T> {
    type Of<'a> = T;
}
#[derive(Clone, Copy)]
struct LentJob {
    kind: TypeId,
    job: NonNull<()>,
}

pub struct Vm<T: Send + 'static> {
    state: Option<NonNull<lua_State>>,
    data: Box<Data>,
    _type: PhantomData<T>,
}

// SAFETY: no state pointer escapes. All userdata moves with the VM and
// is Send. Context borrows are thread-bound and prevent moving the VM.
unsafe impl<T: Send> Send for Vm<T> {}

impl<T: Send> std::ops::Deref for Vm<T> {
    type Target = T;
    fn deref(&self) -> &T {
        self.data.host.downcast_ref().unwrap()
    }
}

impl<T: Send> Vm<T> {
    pub fn new(host: T, limit: usize, seed: u32) -> Self {
        let data = Box::new(Data {
            host: Box::new(host),
            memory: Arc::new(Memory { limit, ..Default::default() }),
            strings: bumpalo::Bump::new(),
            copied: Default::default(),
            job: Default::default(),
        });
        // SAFETY: the stable allocation outlives the state, including close.
        let state = NonNull::new(unsafe { lua_newstate(lua_allocate, ptr::from_ref(&*data).cast_mut().cast(), seed) });
        let vm = Self { state, data, _type: PhantomData };
        if vm.is_open() {
            vm.context().collect_whole_cycles();
        }
        vm
    }
    pub fn memory(&self) -> &Arc<Memory> {
        &self.data.memory
    }
    pub fn is_open(&self) -> bool {
        self.state.is_some()
    }
    pub fn start_job(&mut self) {
        self.data.strings.reset();
        self.data.copied.set(0);
        self.data.memory.failed.store(false, Ordering::Relaxed);
        self.data.memory.refused.store(0, Ordering::Relaxed);
    }
    pub fn context(&self) -> Context<'_> {
        Context { state: self.state.expect("closed Lua VM").as_ptr(), data: &self.data }
    }
    /// Lend job-local data to nested callbacks. Keep the owner and the
    /// restoration guard above the protected call, even for Lua errors.
    pub fn pcall_with<J: 'static>(&self, job: &J, args: i32, results: i32, handler: i32) -> i32 {
        self.lend::<Owned<J>>(job, |l| l.pcall(args, results, handler))
    }
    /// The same with a job that borrows from the caller.
    pub fn pcall_lending<J: JobType>(&self, job: &J::Of<'_>, args: i32, results: i32) -> i32 {
        self.lend::<J>(job, |l| l.pcall(args, results, 0))
    }
    fn lend<J: JobType>(&self, job: &J::Of<'_>, call: impl FnOnce(Context<'_>) -> i32) -> i32 {
        struct Restore<'a>(&'a Data, Option<LentJob>);
        impl Drop for Restore<'_> {
            fn drop(&mut self) {
                self.0.job.set(self.1);
            }
        }
        let lent = LentJob { kind: TypeId::of::<J>(), job: NonNull::from(job).cast() };
        let _restore = Restore(&self.data, self.data.job.replace(Some(lent)));
        call(self.context())
    }

    pub fn close(&mut self) {
        if let Some(state) = self.state.take() {
            // SAFETY: exclusive borrow, one close, userdata still live.
            unsafe { lua_close(state.as_ptr()) }
        }
    }
}
impl<T: Send> Drop for Vm<T> {
    fn drop(&mut self) {
        self.close()
    }
}

#[derive(Clone, Copy)]
pub struct Context<'a> {
    state: *mut lua_State,
    data: &'a Data,
}
impl<'a> Context<'a> {
    pub fn with_job_data<T: 'static, R>(self, read: impl FnOnce(&T) -> R) -> R {
        self.with_lent_job::<Owned<T>, R>(read)
    }
    pub fn with_lent_job<J: JobType, R>(self, read: impl for<'x> FnOnce(&J::Of<'x>) -> R) -> R {
        let lent = self.data.job.get().expect("callback outside a protected job");
        assert!(lent.kind == TypeId::of::<J>(), "Lua job type");
        // SAFETY: lend installs this shared reference only while the thread-bound VM is borrowed, with the
        // type its J names. The closure takes both lifetimes as they come: it cannot return the borrow, nor put one
        // of its own into the job.
        read(unsafe { lent.job.cast::<J::Of<'_>>().as_ref() })
    }

    pub fn host<T: 'static>(self) -> &'a T {
        self.data.host.downcast_ref().expect("Lua host type")
    }
    pub fn copy_bytes(self, bytes: &[u8]) -> &'a [u8] {
        self.data.copied.set(self.data.copied.get().saturating_add(bytes.len()));
        self.data.strings.alloc_slice_copy(bytes)
    }
    /// Working memory of the running job: a raised error skips no destructor, as there is none.
    pub fn alloc_slice<T: Copy>(self, items: impl ExactSizeIterator<Item = T>) -> &'a mut [T] {
        let size = items.len().saturating_mul(std::mem::size_of::<T>());
        self.data.copied.set(self.data.copied.get().saturating_add(size));
        self.data.strings.alloc_slice_fill_iter(items)
    }
    fn copy_str(self, text: &CStr) -> &'a CStr {
        CStr::from_bytes_with_nul(self.copy_bytes(text.to_bytes_with_nul())).unwrap()
    }
}

pub trait Callback {
    fn invoke(ctx: Context<'_>) -> i32;
}
#[derive(Clone, Copy)]
pub struct Function(lua_CFunction);
#[derive(Clone, Copy)]
pub struct Hook(lua_Hook);
impl Function {
    pub const fn new<C: Callback>() -> Self {
        Self(dispatch::<C>)
    }
    pub const BASE: Self = Self(luaopen_base);
    pub const TABLE: Self = Self(luaopen_table);
    pub const STRING: Self = Self(luaopen_string);
    pub const MATH: Self = Self(luaopen_math);
    pub const UTF8: Self = Self(luaopen_utf8);
}
impl Hook {
    pub const fn new<C: Callback>() -> Self {
        Self(hook::<C>)
    }
}

// SAFETY: both entry points are installed only via this module. Lua supplies
// its live state and retains the allocator userdata until lua_close returns.
unsafe extern "C-unwind" fn dispatch<C: Callback>(state: *mut lua_State) -> i32 {
    let mut data = ptr::null_mut();
    let allocator = lua_getallocf(state, &mut data);
    assert!(ptr::fn_addr_eq(allocator, lua_allocate as lua_Alloc) && !data.is_null());
    let ctx = Context { state, data: &*data.cast::<Data>() };
    // The copies of a job count as its memory does. Here no frame of ours is left behind by the error.
    if ctx.data.copied.get() > ctx.data.memory.limit {
        ctx.data.memory.failed.store(true, Ordering::Relaxed);
        return ctx.error_msg(c"not enough memory");
    }
    let n = C::invoke(ctx);
    assert!((0..=ctx.get_top()).contains(&n));
    n
}
unsafe extern "C-unwind" fn hook<C: Callback>(state: *mut lua_State, _: *mut lua_Debug) {
    dispatch::<C>(state);
}

// Match variadic arguments to Lua's format language before crossing the ABI.
fn check_format(fmt: &CStr, mut spec: &[u8]) {
    let mut chars = fmt.to_bytes().iter();
    while let Some(&b) = chars.next() {
        if b != b'%' {
            continue;
        }
        let ch = *chars.next().expect("incomplete Lua format");
        if ch == b'%' {
            continue;
        }
        assert_eq!(Some(&ch), spec.first());
        spec = &spec[1..];
    }
    assert!(spec.is_empty());
}

impl Context<'_> {
    /// Join the first n strings using the standard Lua print buffer.
    pub fn join_tabs(self, n: i32) {
        assert!((0..=self.get_top()).contains(&n));
        let mut b = std::mem::MaybeUninit::<luaL_Buffer>::uninit();
        let b = b.as_mut_ptr();
        // SAFETY: initialized by Lua, used on the same stack without external
        // calls. luaL_prepbuffsize ensures one byte is writable at b.n.
        unsafe {
            luaL_buffinit(self.state, b);
            for i in 1..=n {
                if i > 1 {
                    if (*b).n >= (*b).size {
                        luaL_prepbuffsize(b, 1);
                    }
                    *(*b).b.add((*b).n) = b'\t' as c_char;
                    (*b).n += 1;
                }
                assert_eq!(self.type_of(i), LUA_TSTRING);
                self.push_value(i);
                luaL_addvalue(b);
            }
            luaL_pushresult(b);
        }
    }
}

#[test]
fn native_buffer_layout() {
    assert_eq!(mlua_sys::LUAL_BUFFERSIZE, 1024);
    assert_eq!(std::mem::size_of::<luaL_Buffer>(), 4 * 8 + 1024);
}

#[cfg(test)]
mod tests;

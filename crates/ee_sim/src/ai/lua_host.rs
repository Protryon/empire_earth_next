//! The computer player's Lua runtime (`ee/EECPLua.h`, `EECPLuaState`'s body): one sandboxed, deterministic Lua 5.5
//! state per computer player, through `lua_api` (`mlua-sys`'s types and constants, `lua55` + `vendored`: Lua 5.5
//! compiled unmodified from the `lua-src` crate into the Rust library; the functions declared `extern "C"`, see
//! there).
//!
//! Determinism (lockstep: every peer and every run computes the same; docs/progress/lua.md). The Lua is unmodified,
//! so what its build leaves to chance is fixed here:
//!   - the string hash seed is [`HASH_SEED`] (`lua_newstate`'s argument since 5.5; `luaL_newstate` would take the
//!     time and an address, and `pairs` over string keys would differ between runs);
//!   - `table.sort` is `lua_sort`'s (the library's picks a pivot from the time after an unbalanced partition);
//!   - math.random and the functions libm computes differently per platform are removed, the float texts go
//!     through this module's print, tostring and string.format.
//!
//! Every Lua API call is the one `EECPLua.cpp` made, in its order, so the state allocates the same blocks (the byte
//! count and the collector's pace are the same) and a script sees the same tables:
//!   - the libraries: base, table, string, math, utf8 opened by `luaL_requiref` in that order; the removed names;
//!     print, tostring, setmetatable, require and string.format replaced; each and ai.random/ai.keys added;
//!   - the count hook every [`HOOK_STEP`] instructions, re-armed to 1 once over the budget so that a pcall cannot
//!     swallow the abort; [`charge`] for the bindings' costs;
//!   - the CRT's realloc and free under a byte cap (the refusal sets `alloc_failed`; Lua collects and retries);
//!   - the error texts and statuses (`next.error` lines quote them).
//!
//! Lua raises errors with longjmp: the functions Lua calls, and every function between a protected call and a
//! raise, hold no value with a destructor (only raw pointers, integers and stack arrays). Values that own memory
//! (the error text, the converter's path) live outside the protected calls. The host is reached from Lua through
//! the allocator's user data, as a raw pointer: no Rust reference to it lives across a Lua call.
#![allow(clippy::missing_safety_doc)] // each function's contract is its doc's "Safety:"

use std::ffi::{c_char, c_int, c_void, CStr};
use std::mem::MaybeUninit;
use std::ptr;

use crate::ai::lua_api::*;

use crate::ai::lua_value::{self, Key, Kind, OwnedKey, Tree, Value, MAX_DEPTH};

/// The string hash seed of every state (`lua_newstate`): fixed, so that a table's iteration order is the same in
/// every run and on every peer.
const HASH_SEED: std::ffi::c_uint = 0x5eed_5eed;

/// Instructions between two calls of the count hook (`kEECPLuaHookStep`).
pub(crate) const HOOK_STEP: i64 = 1000;

/// `EECPLuaStatus`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Status {
    Ok = 0,
    NoState,
    NotLoaded,
    NoFile,
    Syntax,
    Runtime,
    Budget,
    Memory,
    BadValue,
}

/// `EECPLuaStatusName`.
pub fn status_name(s: u32) -> &'static CStr {
    match s {
        0 => c"ok",
        1 => c"no Lua state",
        2 => c"no personality loaded",
        3 => c"no such module",
        4 => c"syntax error",
        5 => c"runtime error",
        6 => c"budget exceeded",
        7 => c"out of memory",
        8 => c"bad value",
        _ => c"?",
    }
}

/// A line of script output (print).
pub type WriteFn = fn(context: *mut c_void, text: &CStr);
/// The extension's setup (`EECPLuaConfig::mOpen`): called with the `ai` table on top; may raise a Lua error.
pub(crate) type OpenFn = fn(l: LuaCtx<'_>, context: *mut c_void);
/// Script file reader: given a game-relative path, returns the file bytes if present.
pub type ReadFn = Box<dyn FnMut(&str) -> Option<Vec<u8>>>;

/// What the state is made with (`EECPLuaConfig`).
pub struct Config {
    pub seed: u64,
    pub memory_limit: usize,
    pub budget: i64,
    pub read: Option<ReadFn>,
    pub write: Option<WriteFn>,
    pub write_context: *mut c_void,
    pub check_memory: bool,
    pub(crate) open: Option<OpenFn>,
    pub open_context: *mut c_void,
}

/// One state. Reached through raw pointers only (the allocator's user data while Lua runs).
struct Host {
    config: Config,
    l: *mut lua_State,
    rng: u64,
    bytes: usize,
    peak: usize,
    used: i64,
    over_budget: bool,
    personality: c_int,
    memory: c_int,
    /// the personality's module name, NUL-terminated (empty: none)
    module: Vec<u8>,
    status: Status,
    error: Vec<u8>,
    no_file: bool,
    syntax: bool,
    alloc_failed: bool,
}

/// Owning handle to a sandboxed Lua 5.5 state (`EECPLuaState`).
pub struct LuaHost {
    raw: *mut Host,
}

impl Drop for LuaHost {
    fn drop(&mut self) {
        // SAFETY: `self.raw` was allocated by `Box::into_raw` in `LuaHost::new` and is owned solely by `self`.
        unsafe {
            if !(*self.raw).l.is_null() {
                lua_close((*self.raw).l);
            }
            drop(Box::from_raw(self.raw));
        }
    }
}

// ---- the jobs a protected call runs

#[derive(Clone, Copy, PartialEq, Eq)]
enum JobKind {
    Setup,
    Require,
    Entry,
    Run,
    Restore,
}

/// A protected call's work; it lives on the caller's stack (no destructor).
struct Job {
    kind: JobKind,
    text: *const c_char,
    len: usize,
    chunk: *const c_char,
    value: *const Value,
    reset: bool,
    optional: bool,
    found: bool,
}

impl Job {
    fn new(kind: JobKind) -> Job {
        Job {
            kind,
            text: ptr::null(),
            len: 0,
            chunk: ptr::null(),
            value: ptr::null(),
            reset: false,
            optional: false,
            found: false,
        }
    }
}

const LOADED_KEY: &CStr = c"ee.ai.loaded"; // registry: module name -> its value (false while loading)

fn host_of(l: LuaCtx<'_>) -> *mut Host {
    let mut ud: *mut c_void = ptr::null_mut();
    // SAFETY: `l` is a live state created by `LuaHost::new` with `*mut Host` as allocator userdata.
    unsafe { lua_getallocf(l.raw(), &mut ud) };
    ud.cast::<Host>()
}

/// Short-lived access to `l`'s `Host` (never held across a Lua call).
fn with_host<R>(l: LuaCtx<'_>, f: impl FnOnce(&mut Host) -> R) -> R {
    let h = host_of(l);
    // SAFETY: `h` is the live `Host` for `l`; the borrow ends before returning.
    f(unsafe { &mut *h })
}

// ---- the tree -> Lua (inside a protected call: may raise a memory error)

fn push_key(l: LuaCtx<'_>, k: Key<'_>) {
    match k {
        Key::Int(v) => l.push_integer(v),
        Key::Str(s) => l.push_bytes(s),
    }
}

fn push_value(l: LuaCtx<'_>, v: &Value, depth: usize) {
    if depth > MAX_DEPTH {
        l.error_msg(c"the value is nested too deep");
    }
    l.check_stack_msg(4, c"the value");
    match v.kind() {
        Kind::Nil => l.push_nil(),
        Kind::Bool => l.push_boolean(v.boolean()),
        Kind::Int => l.push_integer(v.int()),
        Kind::Str => l.push_bytes(v.text()),
        Kind::Array => {
            let n = v.count();
            l.create_table(n as i32, 0);
            for i in 0..n {
                push_value(l, v.item(i), depth + 1);
                l.raw_seti(-2, i as i64 + 1);
            }
        }
        Kind::Map => {
            let n = v.count();
            l.create_table(0, n as i32);
            for i in 0..n {
                push_key(l, v.key(i));
                push_value(l, v.item(i), depth + 1);
                l.raw_set(-3);
            }
        }
    }
}

// ---- Lua tables -> the tree (outside a protected call: nothing here raises)

struct Converter<'a> {
    l: LuaCtx<'a>,
    /// the tables on the current path (a cycle), compared, never ordered
    open: Vec<*const c_void>,
    path: Vec<u8>,
    error: Vec<u8>,
}

impl<'a> Converter<'a> {
    fn new(l: LuaCtx<'a>, path: &[u8]) -> Converter<'a> {
        Converter { l, open: Vec::new(), path: path.to_vec(), error: Vec::new() }
    }

    fn fail(&mut self, what: &[u8]) -> Option<Value> {
        self.error = if self.path.is_empty() { b"the value".to_vec() } else { self.path.clone() };
        self.error.extend_from_slice(b": ");
        self.error.extend_from_slice(what);
        None
    }

    fn convert(&mut self, index: i32) -> Option<Value> {
        let l = self.l;
        match l.type_of(index) {
            LUA_TNIL => Some(Value::Nil),
            LUA_TBOOLEAN => Some(Value::Bool(l.to_boolean(index))),
            LUA_TNUMBER => {
                if !l.is_integer(index) {
                    return self.fail(b"a float (only integers, strings, booleans and tables)");
                }
                Some(Value::Int(l.to_integer(index)))
            }
            LUA_TSTRING => Some(Value::Str(l.to_bytes(index).unwrap_or(&[]).to_vec())),
            LUA_TTABLE => self.table(l.abs_index(index)),
            t => {
                let mut what = b"a ".to_vec();
                what.extend_from_slice(l.type_name(t).to_bytes());
                what.extend_from_slice(b" (only integers, strings, booleans and tables)");
                self.fail(&what)
            }
        }
    }

    fn table(&mut self, index: i32) -> Option<Value> {
        let l = self.l;
        let table = l.to_pointer(index);
        if self.open.contains(&table) {
            return self.fail(b"a cycle");
        }
        if self.open.len() >= MAX_DEPTH {
            return self.fail(b"nested too deep");
        }
        if l.get_metatable(index) {
            l.pop(1);
            return self.fail(b"a table with a metatable");
        }
        if !l.check_stack(4) {
            return self.fail(b"no Lua stack left");
        }
        self.open.push(table);
        let mut fields: Vec<(OwnedKey, Value)> = Vec::new();
        let top = l.get_top();
        let path_length = self.path.len();
        let mut ok = true;
        l.push_nil();
        while ok && l.next(index) {
            let key_type = l.type_of(-2);
            let key = if key_type == LUA_TNUMBER && l.is_integer(-2) {
                let k = l.to_integer(-2);
                self.path.extend_from_slice(format!("[{k}]").as_bytes());
                OwnedKey::Int(k)
            } else if key_type == LUA_TSTRING {
                let s = l.to_bytes(-2).unwrap_or(&[]);
                self.path.push(b'.');
                self.path.extend_from_slice(s);
                OwnedKey::Str(s.to_vec())
            } else {
                self.fail(if key_type == LUA_TNUMBER {
                    b"a float key"
                } else {
                    b"a key that is not an integer or a string"
                });
                ok = false;
                break;
            };
            match self.convert(l.get_top()) {
                Some(v) => fields.push((key, v)),
                None => ok = false,
            }
            self.path.truncate(path_length);
            l.pop(1);
        }
        l.set_top(top);
        self.open.pop();
        if !ok {
            return None;
        }
        fields.sort_by(|a, b| a.0.as_key().cmp(&b.0.as_key()));
        let array =
            !fields.is_empty() && fields.iter().enumerate().all(|(i, (k, _))| *k == OwnedKey::Int(i as i64 + 1));
        Some(if array { Value::Array(fields.into_iter().map(|(_, v)| v).collect()) } else { Value::Map(fields) })
    }

    /// `convert`'s walk without the value (no copies, no path, no sort): false exactly where `convert` fails, in the
    /// same Lua calls. Run after every step under `check_memory`; a failure converts again for the message.
    fn check(&mut self, index: i32) -> bool {
        let l = self.l;
        match l.type_of(index) {
            LUA_TNIL | LUA_TBOOLEAN | LUA_TSTRING => true,
            LUA_TNUMBER => l.is_integer(index),
            LUA_TTABLE => self.check_table(l.abs_index(index)),
            _ => false,
        }
    }

    fn check_table(&mut self, index: i32) -> bool {
        let l = self.l;
        let table = l.to_pointer(index);
        if self.open.contains(&table) || self.open.len() >= MAX_DEPTH {
            return false;
        }
        if l.get_metatable(index) {
            l.pop(1);
            return false;
        }
        if !l.check_stack(4) {
            return false;
        }
        self.open.push(table);
        let top = l.get_top();
        let mut ok = true;
        l.push_nil();
        while ok && l.next(index) {
            let key_type = l.type_of(-2);
            if !(key_type == LUA_TNUMBER && l.is_integer(-2)) && key_type != LUA_TSTRING {
                ok = false;
                break;
            }
            ok = self.check(l.get_top());
            l.pop(1);
        }
        l.set_top(top);
        self.open.pop();
        ok
    }
}

// ---- the runtime's Lua functions (no value with a destructor in any of them)

/// tostring without addresses: a table, function or userdata without __tostring is its type's name.
fn deterministic_tostring(l: LuaCtx<'_>, index: i32) -> *const c_char {
    let index = l.abs_index(index);
    // SAFETY: `l` is a live state.
    unsafe {
        match l.type_of(index) {
            LUA_TTABLE | LUA_TFUNCTION | LUA_TUSERDATA | LUA_TLIGHTUSERDATA | LUA_TTHREAD => {
                if luaL_getmetafield(l.raw(), index as c_int, c"__tostring".as_ptr()) == LUA_TNIL {
                    l.push_cstr(l.type_name(l.type_of(index)));
                    return l.to_cstr(-1).map_or(ptr::null(), CStr::as_ptr);
                }
                l.pop(1);
            }
            LUA_TNUMBER if !l.is_integer(index) => {
                if let Some(text) = non_finite_text(l.to_number(index)) {
                    l.push_cstr(text);
                    return l.to_cstr(-1).map_or(ptr::null(), CStr::as_ptr);
                }
            }
            _ => {}
        }
        luaL_tolstring(l.raw(), index as c_int, ptr::null_mut())
    }
}

/// One spelling of NaN and the infinities (the C libraries differ: UCRT prints "-nan(ind)"); None for a finite float,
/// whose text is Lua's (%.15g, or %.17g when that does not read back: correctly rounded by every C library we build
/// with).
fn non_finite_text(v: lua_Number) -> Option<&'static CStr> {
    if v.is_nan() {
        Some(c"nan")
    } else if v == f64::INFINITY {
        Some(c"inf")
    } else if v == f64::NEG_INFINITY {
        Some(c"-inf")
    } else {
        None
    }
}

unsafe extern "C-unwind" fn lua_tostring_fn(l: *mut lua_State) -> c_int {
    luaL_checkany(l, 1);
    deterministic_tostring(LuaCtx::from_raw(l), 1);
    1
}

unsafe extern "C-unwind" fn lua_print(l: *mut lua_State) -> c_int {
    let ctx = LuaCtx::from_raw(l);
    let n = ctx.get_top();
    let mut b = MaybeUninit::<luaL_Buffer>::uninit();
    let b = b.as_mut_ptr();
    luaL_buffinit(l, b);
    for i in 1..=n {
        if i > 1 {
            if (*b).n >= (*b).size {
                luaL_prepbuffsize(b, 1);
            }
            *(*b).b.add((*b).n) = b'\t' as c_char;
            (*b).n += 1;
        }
        deterministic_tostring(ctx, i);
        luaL_addvalue(b);
    }
    luaL_pushresult(b);
    let h = host_of(ctx);
    if let (Some(w), Some(s)) = ((*h).config.write, ctx.to_cstr(-1)) {
        w((*h).config.write_context, s);
    }
    0
}

/// string.format, refusing what prints differently per platform: %p (an address), %a (hex floats), %q of a float
/// (hex floats too) and a non-finite float in a float conversion. %s of a table and the like prints its type's name.
/// (The original's `strchr` tests also match the terminating NUL: a NUL counts as a flag and as a float conversion.)
unsafe extern "C-unwind" fn lua_format(l: *mut lua_State) -> c_int {
    const FLAGS: &[u8] = b"-+ #0123456789.\0";
    const FLOATS: &[u8] = b"eEfFgG\0";
    let ctx = LuaCtx::from_raw(l);
    let mut n = 0usize;
    let f = luaL_checklstring(l, 1, &mut n).cast::<u8>();
    let mut argument: i32 = 1;
    let mut i = 0usize;
    while i < n {
        if *f.add(i) != b'%' {
            i += 1;
            continue;
        }
        i += 1;
        if i < n && *f.add(i) == b'%' {
            i += 1;
            continue;
        }
        while i < n && FLAGS.contains(&*f.add(i)) {
            i += 1;
        }
        if i >= n {
            break;
        }
        let c = *f.add(i);
        argument += 1;
        if c == b'p' {
            return luaL_error(l, c"string.format: %%p prints an address".as_ptr());
        }
        if c == b'a' || c == b'A' {
            return luaL_error(l, c"string.format: %%%c differs between platforms".as_ptr(), c as c_char as c_int);
        }
        if argument > ctx.get_top() {
            i += 1;
            continue; // the original reports the missing argument
        }
        let is_float = ctx.type_of(argument) == LUA_TNUMBER && !ctx.is_integer(argument);
        if c == b's' && is_float {
            if let Some(text) = non_finite_text(ctx.to_number(argument)) {
                ctx.push_cstr(text);
                ctx.replace(argument);
            }
        }
        if c == b'q' && is_float {
            return luaL_error(l, c"string.format: %%q of a float differs between platforms".as_ptr());
        }
        if FLOATS.contains(&c) && ctx.type_of(argument) == LUA_TNUMBER {
            let v = ctx.to_number(argument);
            #[allow(clippy::eq_op)]
            if v.is_nan() || v - v != 0.0 {
                return luaL_error(
                    l,
                    c"string.format: %%%c of nan or inf differs between platforms".as_ptr(),
                    c as c_char as c_int,
                );
            }
        }
        if c == b's' && ctx.type_of(argument) != LUA_TSTRING && ctx.type_of(argument) != LUA_TNUMBER {
            deterministic_tostring(ctx, argument);
            ctx.replace(argument);
        }
        i += 1;
    }
    ctx.push_value(lua_upvalueindex(1));
    ctx.insert(1);
    ctx.call(ctx.get_top() - 1, 1);
    1
}

/// setmetatable, refusing __gc and __mode: finalisers and weak tables run when the collector decides.
unsafe extern "C-unwind" fn lua_setmetatable_fn(l: *mut lua_State) -> c_int {
    let ctx = LuaCtx::from_raw(l);
    if ctx.is_table(2) {
        for name in [c"__gc", c"__mode"] {
            ctx.push_cstr(name);
            if ctx.raw_get(2) != LUA_TNIL {
                return luaL_error(
                    l,
                    c"setmetatable: %s is not allowed (the collector's timing is not deterministic)".as_ptr(),
                    name.as_ptr(),
                );
            }
            ctx.pop(1);
        }
    }
    ctx.push_value(lua_upvalueindex(1));
    ctx.insert(1);
    ctx.call(ctx.get_top() - 1, 1);
    1
}

/// A key being sorted, in a Lua userdata (the C++'s `SortEntry`, the same size: the state allocates the same).
#[derive(Clone, Copy)]
struct SortEntry {
    is_string: c_int,
    int: lua_Integer,
    string: *const c_char,
    length: usize,
    index: lua_Integer,
}

fn sort_order(a: &SortEntry, b: &SortEntry) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    if a.is_string != b.is_string {
        return if a.is_string == 0 { Ordering::Less } else { Ordering::Greater };
    }
    if a.is_string == 0 {
        return a.int.cmp(&b.int);
    }
    // Safety: the keys table keeps the strings alive and in place
    let (x, y) = unsafe {
        let x = if a.length == 0 || a.string.is_null() {
            &[]
        } else {
            std::slice::from_raw_parts(a.string.cast::<u8>(), a.length)
        };
        let y = if b.length == 0 || b.string.is_null() {
            &[]
        } else {
            std::slice::from_raw_parts(b.string.cast::<u8>(), b.length)
        };
        (x, y)
    };
    x.cmp(y)
}

/// Pushes an array of t's keys in the total order: integers ascending, then strings by bytes.
fn push_sorted_keys(l: LuaCtx<'_>, table: i32) {
    let table = l.abs_index(table);
    l.check_type(table, LUA_TTABLE);
    l.new_table(); // the keys as found
    let keys = l.get_top();
    let mut n: i64 = 0;
    l.push_nil();
    while l.next(table) {
        l.pop(1);
        let t = l.type_of(-1);
        if t == LUA_TNUMBER && !l.is_integer(-1) {
            l.error_msg(c"each: a float key (keys are integers or strings)");
        }
        if t != LUA_TNUMBER && t != LUA_TSTRING {
            // SAFETY: `l` is live and `type_name` returns a NUL-terminated C string.
            unsafe {
                luaL_error(l.raw(), c"each: a %s key (keys are integers or strings)".as_ptr(), l.type_name(t).as_ptr());
            }
        }
        l.push_value(-1);
        n += 1;
        l.raw_seti(keys, n);
    }
    let count = n as usize;
    // SAFETY: Lua allocates `count * size_of::<SortEntry>()` bytes of aligned userdata kept live on the stack.
    unsafe {
        let e = lua_newuserdatauv(l.raw(), count * std::mem::size_of::<SortEntry>(), 0).cast::<SortEntry>();
        for i in 0..count {
            l.raw_geti(keys, i as i64 + 1);
            let is_string = l.type_of(-1) == LUA_TSTRING;
            let mut length = 0usize;
            let string = if is_string { lua_tolstring(l.raw(), -1, &mut length) } else { ptr::null() };
            e.add(i).write(SortEntry {
                is_string: is_string as c_int,
                int: if is_string { 0 } else { l.to_integer(-1) as lua_Integer },
                string,
                length,
                index: i as lua_Integer + 1,
            });
            l.pop(1);
        }
        if count > 0 {
            std::slice::from_raw_parts_mut(e, count).sort_by(sort_order);
        }
        l.create_table(n as i32, 0);
        for i in 0..count {
            l.raw_geti(keys, (*e.add(i)).index as i64);
            l.raw_seti(-2, i as i64 + 1);
        }
    }
    l.replace(keys); // the sorted array in the keys' place
    l.set_top(keys);
}

unsafe extern "C-unwind" fn lua_each_next(l: *mut lua_State) -> c_int {
    let ctx = LuaCtx::from_raw(l);
    let mut i = ctx.to_integer(lua_upvalueindex(3));
    loop {
        i += 1;
        if ctx.raw_geti(lua_upvalueindex(2), i) == LUA_TNIL {
            return 0;
        }
        ctx.push_value(-1);
        if ctx.raw_get(lua_upvalueindex(1)) != LUA_TNIL {
            // a key removed meanwhile is skipped
            ctx.push_integer(i);
            ctx.replace(lua_upvalueindex(3));
            return 2;
        }
        ctx.pop(2);
    }
}

/// for k, v in each(t): t's keys in the total order (the keys are taken when the loop starts).
unsafe extern "C-unwind" fn lua_each(l: *mut lua_State) -> c_int {
    let ctx = LuaCtx::from_raw(l);
    ctx.check_type(1, LUA_TTABLE);
    ctx.set_top(1);
    push_sorted_keys(ctx, 1);
    ctx.push_integer(0);
    ctx.push_cclosure(lua_each_next, 3);
    1
}

unsafe extern "C-unwind" fn lua_keys(l: *mut lua_State) -> c_int {
    let ctx = LuaCtx::from_raw(l);
    ctx.check_type(1, LUA_TTABLE);
    ctx.set_top(1);
    push_sorted_keys(ctx, 1);
    1
}

/// ai.random(n): 1..n; ai.random(lo, hi): lo..hi (uniform: rejection sampling).
unsafe extern "C-unwind" fn lua_random(l: *mut lua_State) -> c_int {
    let ctx = LuaCtx::from_raw(l);
    let (lo, hi) = if ctx.get_top() >= 2 {
        let lo = luaL_checkinteger(l, 1);
        (lo, luaL_checkinteger(l, 2))
    } else {
        (1, luaL_checkinteger(l, 1))
    };
    if lo > hi {
        luaL_argerror(l, if ctx.get_top() >= 2 { 2 } else { 1 }, c"interval is empty".as_ptr());
    }
    let h = host_of(ctx);
    let range = (hi as u64).wrapping_sub(lo as u64).wrapping_add(1); // 0: the whole 64-bit range
    let mut x = lua_value::splitmix(&mut (*h).rng);
    if range != 0 {
        let threshold = 0u64.wrapping_sub(range) % range; // 2^64 mod range: the draws below it are biased
        while x < threshold {
            x = lua_value::splitmix(&mut (*h).rng);
        }
        x %= range;
    }
    ctx.push_integer((lo as u64).wrapping_add(x) as i64);
    1
}

/// A module name: letters, digits and _ in parts joined by single dots, at most 96 bytes.
pub fn module_name(name: &[u8]) -> bool {
    if name.is_empty() || name.len() > 96 {
        return false;
    }
    let mut start = true;
    for &c in name {
        if c == b'.' {
            if start {
                return false;
            }
            start = true;
        } else if c.is_ascii_alphanumeric() || c == b'_' {
            start = false;
        } else {
            return false;
        }
    }
    !start
}

/// `ai\<name with dots as folders>.lua` and the chunk name `@ai/<name with dots as folders>.lua`, NUL-terminated
/// (a checked name: at most 96 bytes).
pub fn module_paths(name: &[u8]) -> ([u8; 128], [u8; 128]) {
    let mut path = [0u8; 128];
    let mut chunk = [0u8; 128];
    let mut p = 0;
    let mut c = 0;
    for &b in b"ai\\" {
        path[p] = b;
        p += 1;
    }
    for &b in b"@ai/" {
        chunk[c] = b;
        c += 1;
    }
    for &b in name {
        path[p] = if b == b'.' { b'\\' } else { b };
        chunk[c] = if b == b'.' { b'/' } else { b };
        p += 1;
        c += 1;
    }
    for &b in b".lua" {
        path[p] = b;
        chunk[c] = b;
        p += 1;
        c += 1;
    }
    (path, chunk)
}

/// Reads a module through the config's reader and compiles it (text only) -> the lua_load status, -1 when there is
/// no such file. Compiling does not raise (a protected parse), so the text is released before anything can.
fn load_module(l: LuaCtx<'_>, path: &CStr, chunk: &CStr) -> c_int {
    let bytes = with_host(l, |h| {
        let reader = h.config.read.as_mut()?;
        let path_str = path.to_str().ok()?;
        reader(path_str)
    });
    let Some(text) = bytes else {
        return -1;
    };
    // SAFETY: `luaL_loadbufferx` does not raise; `text` is dropped right after.
    unsafe { luaL_loadbufferx(l.raw(), text.as_ptr().cast(), text.len(), chunk.as_ptr(), c"t".as_ptr()) }
}

/// require(name): Data/ai/<name with dots as folders>.lua, loaded once per state.
unsafe extern "C-unwind" fn lua_require(l: *mut lua_State) -> c_int {
    let ctx = LuaCtx::from_raw(l);
    let name = luaL_checklstring(l, 1, ptr::null_mut());
    ctx.set_top(1);
    if !module_name(CStr::from_ptr(name).to_bytes()) {
        (*host_of(ctx)).no_file = true;
        return luaL_error(
            l,
            c"require: '%s' is not a module name (letters, digits, _ and dots: Data/ai/a/b.lua is 'a.b')".as_ptr(),
            name,
        );
    }
    ctx.get_field(LUA_REGISTRYINDEX, LOADED_KEY); // 2
    lua_getfield(l, 2, name);
    if ctx.to_boolean(-1) {
        return 1;
    }
    if ctx.type_of(-1) == LUA_TBOOLEAN {
        return luaL_error(l, c"require: '%s' requires itself".as_ptr(), name);
    }
    ctx.pop(1);
    let (path, chunk) = module_paths(CStr::from_ptr(name).to_bytes());
    let path_cstr = CStr::from_bytes_until_nul(&path).unwrap_or(c"");
    let chunk_cstr = CStr::from_bytes_until_nul(&chunk).unwrap_or(c"");
    let status = load_module(ctx, path_cstr, chunk_cstr);
    if status == -1 {
        (*host_of(ctx)).no_file = true;
        return luaL_error(l, c"require: no module '%s' (Data/%s)".as_ptr(), name, chunk.as_ptr().add(1));
    }
    if status != LUA_OK {
        (*host_of(ctx)).syntax = status == LUA_ERRSYNTAX;
        lua_error(l);
    }
    ctx.push_boolean(false); // loading
    lua_setfield(l, 2, name);
    ctx.push_value(1);
    if ctx.pcall(1, 1, 0) != LUA_OK {
        ctx.push_nil();
        lua_setfield(l, 2, name);
        lua_error(l);
    }
    if ctx.is_nil(-1) {
        ctx.pop(1);
        ctx.push_boolean(true);
    }
    ctx.push_value(-1);
    lua_setfield(l, 2, name);
    1
}

unsafe extern "C-unwind" fn lua_hook(l: *mut lua_State, _ar: *mut lua_Debug) {
    let ctx = LuaCtx::from_raw(l);
    let h = host_of(ctx);
    (*h).used += HOOK_STEP;
    over_budget(ctx);
}

/// Over the budget: raises, and keeps raising at every instruction, so that a script's pcall cannot swallow it.
fn over_budget(l: LuaCtx<'_>) {
    let h = host_of(l);
    // SAFETY: `h` is the live `Host` for `l`; no Rust reference lives across `luaL_error`.
    unsafe {
        if (*h).over_budget || (*h).used > (*h).config.budget {
            if !(*h).over_budget {
                (*h).over_budget = true;
                lua_sethook(l.raw(), Some(lua_hook), LUA_MASKCOUNT, 1);
            }
            luaL_error(
                l.raw(),
                c"instruction budget exceeded (%I instructions)".as_ptr(),
                (*h).config.budget as lua_Integer,
            );
        }
    }
}

/// `ai.used()`: pushes the call's count so far and its budget -> 2.
pub(crate) fn used_binding(l: LuaCtx<'_>) -> c_int {
    let (used, budget) = with_host(l, |h| (h.used, h.config.budget));
    l.push_integer(used);
    l.push_integer(budget);
    2
}

/// A C function's cost in instruction equivalents (`EECPLuaState::Charge`): added to the call's count, which the
/// budget bounds; over the budget it raises as the hook does.
pub(crate) fn charge(l: LuaCtx<'_>, amount: i64) {
    if amount > 0 {
        with_host(l, |h| h.used += amount);
    }
    over_budget(l);
}

unsafe extern "C" fn lua_allocate(ud: *mut c_void, block: *mut c_void, old: usize, new: usize) -> *mut c_void {
    let h = ud.cast::<Host>();
    let old = if block.is_null() { 0 } else { old }; // then it is the object's type
    if new == 0 {
        libc::free(block);
        (*h).bytes = (*h).bytes.wrapping_sub(old);
        return ptr::null_mut();
    }
    if new > old && (*h).bytes.wrapping_sub(old).wrapping_add(new) > (*h).config.memory_limit {
        (*h).alloc_failed = true;
        return ptr::null_mut(); // Lua collects and tries once more, then raises "not enough memory"
    }
    let b = libc::realloc(block, new);
    if b.is_null() {
        (*h).alloc_failed = true;
        return ptr::null_mut();
    }
    (*h).bytes = (*h).bytes.wrapping_sub(old).wrapping_add(new);
    if (*h).bytes > (*h).peak {
        (*h).peak = (*h).bytes;
    }
    b
}

unsafe extern "C-unwind" fn lua_panic(l: *mut lua_State) -> c_int {
    let ctx = LuaCtx::from_raw(l);
    let text = ctx.to_cstr(-1).map_or("?".into(), CStr::to_string_lossy);
    eprintln!("EECPLua: unprotected Lua error: {text}");
    std::process::abort();
}

/// The message handler: the error as text (no addresses) with a traceback.
unsafe extern "C-unwind" fn lua_message(l: *mut lua_State) -> c_int {
    let ctx = LuaCtx::from_raw(l);
    let m = if ctx.type_of(1) == LUA_TSTRING {
        ctx.to_cstr(1).map_or(ptr::null(), CStr::as_ptr)
    } else {
        deterministic_tostring(ctx, 1)
    };
    luaL_traceback(l, l, m, 1);
    1
}

// ---- the protected calls

const BASE_REMOVED: [&CStr; 5] = [c"dofile", c"loadfile", c"load", c"collectgarbage", c"warn"];
const STRING_REMOVED: [&CStr; 4] = [c"dump", c"pack", c"packsize", c"unpack"];
const MATH_REMOVED: [&CStr; 10] =
    [c"random", c"randomseed", c"sin", c"cos", c"tan", c"asin", c"acos", c"atan", c"exp", c"log"];

fn setup(l: LuaCtx<'_>) {
    let h = host_of(l);
    // SAFETY: `l` is a freshly created live `lua_State`, and `h` is its `Host`.
    unsafe {
        luaL_requiref(l.raw(), c"_G".as_ptr(), luaopen_base, 1);
        luaL_requiref(l.raw(), c"table".as_ptr(), luaopen_table, 1);
        luaL_requiref(l.raw(), c"string".as_ptr(), luaopen_string, 1);
        luaL_requiref(l.raw(), c"math".as_ptr(), luaopen_math, 1);
        luaL_requiref(l.raw(), c"utf8".as_ptr(), luaopen_utf8, 1);
    }
    l.set_top(0);
    l.push_global_table(); // 1
    for n in BASE_REMOVED {
        l.push_nil();
        l.set_field(1, n);
    }
    l.push_cfunction(lua_print);
    l.set_field(1, c"print");
    l.push_cfunction(lua_tostring_fn);
    l.set_field(1, c"tostring");
    l.get_field(1, c"setmetatable");
    l.push_cclosure(lua_setmetatable_fn, 1);
    l.set_field(1, c"setmetatable");
    l.push_cfunction(lua_require);
    l.set_field(1, c"require");
    l.push_cfunction(lua_each);
    l.set_field(1, c"each");
    l.new_table();
    l.push_cfunction(lua_random);
    l.set_field(-2, c"random");
    l.push_cfunction(lua_keys);
    l.set_field(-2, c"keys");
    let (open_fn, open_ctx) = with_host(l, |h| (h.config.open, h.config.open_context));
    if let Some(open) = open_fn {
        open(l, open_ctx);
    }
    l.set_field(1, c"ai");
    l.get_field(1, c"string"); // 2 (also the strings' __index)
    for n in STRING_REMOVED {
        l.push_nil();
        l.set_field(2, n);
    }
    l.get_field(2, c"format");
    l.push_cclosure(lua_format, 1);
    l.set_field(2, c"format");
    l.get_field(1, c"math"); // 3
    for n in MATH_REMOVED {
        l.push_nil();
        l.set_field(3, n);
    }
    l.get_field(1, c"table"); // 4
    l.push_cfunction(super::lua_sort::lua_table_sort);
    l.set_field(4, c"sort");
    l.set_top(0);
    l.new_table();
    l.set_field(LUA_REGISTRYINDEX, LOADED_KEY);
    l.new_table();
    // SAFETY: `l` and `h` are live.
    unsafe { (*h).memory = luaL_ref(l.raw(), LUA_REGISTRYINDEX) };
}

unsafe extern "C-unwind" fn run_job(l: *mut lua_State) -> c_int {
    let ctx = LuaCtx::from_raw(l);
    let j = lua_touserdata(l, 1).cast::<Job>();
    let h = host_of(ctx);
    ctx.set_top(0);
    match (*j).kind {
        JobKind::Setup => {
            setup(ctx);
            0
        }
        JobKind::Require => {
            if (*j).reset {
                ctx.new_table();
                ctx.set_field(LUA_REGISTRYINDEX, LOADED_KEY);
            }
            ctx.push_cfunction(lua_require);
            lua_pushstring(l, (*j).text);
            ctx.call(1, 1);
            if !ctx.is_table(1) {
                return luaL_error(
                    l,
                    c"personality '%s': the script returns a %s, not a table".as_ptr(),
                    (*j).text,
                    ctx.type_name(ctx.type_of(1)).as_ptr(),
                );
            }
            if ctx.get_field(1, c"step") != LUA_TFUNCTION {
                return luaL_error(l, c"personality '%s': no step function".as_ptr(), (*j).text);
            }
            ctx.pop(1);
            luaL_unref(l, LUA_REGISTRYINDEX, (*h).personality);
            (*h).personality = luaL_ref(l, LUA_REGISTRYINDEX);
            0
        }
        JobKind::Entry => {
            ctx.raw_geti(LUA_REGISTRYINDEX, (*h).personality as i64);
            if lua_getfield(l, 1, (*j).text) != LUA_TFUNCTION {
                if (*j).optional {
                    (*j).found = false;
                    return 0;
                }
                return luaL_error(l, c"the personality has no %s function".as_ptr(), (*j).text);
            }
            (*j).found = true;
            if (*j).value.is_null() {
                ctx.push_nil();
            } else {
                push_value(ctx, &*(*j).value, 0);
            }
            ctx.raw_geti(LUA_REGISTRYINDEX, (*h).memory as i64);
            ctx.call(2, 1);
            1
        }
        JobKind::Run => {
            let status = luaL_loadbufferx(l, (*j).text, (*j).len, (*j).chunk, c"t".as_ptr());
            if status != LUA_OK {
                (*h).syntax = status == LUA_ERRSYNTAX;
                lua_error(l);
            }
            ctx.call(0, 1);
            1
        }
        JobKind::Restore => {
            push_value(ctx, &*(*j).value, 0);
            luaL_unref(l, LUA_REGISTRYINDEX, (*h).memory);
            (*h).memory = luaL_ref(l, LUA_REGISTRYINDEX);
            0
        }
    }
}

fn joined(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut v = a.to_vec();
    v.extend_from_slice(b": ");
    v.extend_from_slice(b);
    v
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

fn module_bytes(m: &[u8]) -> &[u8] {
    if m.is_empty() {
        m
    } else {
        &m[..m.len() - 1]
    }
}

const MEMORY_MAGIC: &[u8; 4] = b"EELM";
const MEMORY_VERSION: u8 = 1;

// ---- the state's entry points (`EECPLuaState`'s methods)

impl LuaHost {
    /// Makes a state (`EECPLuaState::EECPLuaState`): check [`is_open`].
    pub fn new(config: Config) -> LuaHost {
        let rng = config.seed;
        let raw = Box::into_raw(Box::new(Host {
            config,
            l: ptr::null_mut(),
            rng,
            bytes: 0,
            peak: 0,
            used: 0,
            over_budget: false,
            personality: LUA_NOREF,
            memory: LUA_NOREF,
            module: Vec::new(),
            status: Status::Ok,
            error: Vec::new(),
            no_file: false,
            syntax: false,
            alloc_failed: false,
        }));
        let mut host = LuaHost { raw };
        // SAFETY: `raw` is heap-allocated and pinned for the lifetime of `host`; Lua receives `raw` as allocator ud.
        unsafe {
            (*host.raw).l = lua_newstate(lua_allocate, host.raw.cast(), HASH_SEED);
            if (*host.raw).l.is_null() {
                host.fail(Status::NoState, b"lua_newstate failed (memory limit too small?)".to_vec());
                return host;
            }
            lua_atpanic((*host.raw).l, lua_panic);
        }
        let mut j = Job::new(JobKind::Setup);
        if !host.call(&mut j, None, b"setup") {
            // SAFETY: `host.raw` is owned by `host` and no Lua call is active.
            let e = unsafe {
                let e = std::mem::take(&mut (*host.raw).error);
                lua_close((*host.raw).l);
                (*host.raw).l = ptr::null_mut();
                e
            };
            host.fail(Status::NoState, e);
        }
        host
    }

    /// Shared access to the inner `Host` while no Lua call is active.
    #[inline(always)]
    fn host(&self) -> &Host {
        // SAFETY: `self.raw` is owned by `self` and no Lua call is active while `&self` is borrowed.
        unsafe { &*self.raw }
    }

    /// Exclusive access to the inner `Host` while no Lua call is active (never held across a Lua API call).
    #[inline(always)]
    fn host_mut(&mut self) -> &mut Host {
        // SAFETY: `self.raw` is owned by `self` and no Lua call is active while this short borrow lives.
        unsafe { &mut *self.raw }
    }

    fn fail(&mut self, status: Status, error: Vec<u8>) -> bool {
        let h = self.host_mut();
        h.status = status;
        h.error = error;
        false
    }

    fn no_state(&mut self) -> bool {
        self.fail(Status::NoState, b"no Lua state".to_vec())
    }

    /// Runs a job in lua_pcall with the budget; with `result`, converts the job's result into it.
    fn call(&mut self, job: &mut Job, result: Option<&mut Value>, what: &[u8]) -> bool {
        let h = self.raw;
        // SAFETY: `h` is owned by `self`; we never hold a `&mut Host` across any Lua API call.
        unsafe {
            let ctx = LuaCtx::from_raw((*h).l);
            (*h).status = Status::Ok;
            (*h).error.clear();
            let base = ctx.get_top();
            ctx.push_cfunction(lua_message);
            ctx.push_cfunction(run_job);
            lua_pushlightuserdata(ctx.raw(), std::ptr::from_mut(job).cast());
            (*h).used = 0;
            (*h).over_budget = false;
            (*h).no_file = false;
            (*h).syntax = false;
            (*h).alloc_failed = false;
            lua_sethook(ctx.raw(), Some(lua_hook), LUA_MASKCOUNT, HOOK_STEP as c_int);
            let status = ctx.pcall(1, 1, base + 1);
            lua_sethook(ctx.raw(), None, 0, 0);
            let mut ok = true;
            if status != LUA_OK {
                let msg = ctx.to_cstr(-1).map_or(&b"error"[..], CStr::to_bytes);
                let message = joined(what, msg);
                // a memory error re-raised by require arrives as a runtime error with Lua's memory message
                let memory = status == LUA_ERRMEM || ((*h).alloc_failed && contains(&message, b"not enough memory"));
                let s = if (*h).over_budget {
                    Status::Budget
                } else if memory {
                    Status::Memory
                } else if (*h).syntax {
                    Status::Syntax
                } else if (*h).no_file {
                    Status::NoFile
                } else {
                    Status::Runtime
                };
                ok = self.fail(s, message);
            } else if let Some(out) = result {
                let mut c = Converter::new(ctx, b"result");
                match c.convert(-1) {
                    Some(v) => *out = v,
                    None => ok = self.fail(Status::BadValue, joined(what, &c.error)),
                }
            }
            ctx.set_top(base);
            ok
        }
    }

    pub fn is_open(&self) -> bool {
        !self.host().l.is_null()
    }
    pub fn status(&self) -> Status {
        self.host().status
    }
    pub fn error(&self) -> &[u8] {
        &self.host().error
    }
    pub fn used(&self) -> i64 {
        self.host().used
    }
    pub fn memory_used(&self) -> usize {
        self.host().bytes
    }
    pub fn memory_peak(&self) -> usize {
        self.host().peak
    }
    pub fn rng_state(&self) -> u64 {
        self.host().rng
    }
    pub fn random(&mut self) -> u64 {
        lua_value::splitmix(&mut self.host_mut().rng)
    }

    /// `LoadPersonality` (`reload` false) / `Reload` (true): require(module), which must return a table with a step
    /// function.
    pub fn load(&mut self, module: Option<&CStr>, reload: bool) -> bool {
        if !self.is_open() {
            return self.no_state();
        }
        let text = {
            let h = self.host_mut();
            if reload {
                if h.module.is_empty() {
                    return self.fail(Status::NotLoaded, b"no personality loaded".to_vec());
                }
            } else {
                h.module = module.expect("module name required").to_bytes_with_nul().to_vec();
            }
            h.module.clone()
        };
        let mut j = Job::new(JobKind::Require);
        j.text = text.as_ptr().cast();
        j.reset = reload;
        self.call(&mut j, None, &text[..text.len() - 1])
    }

    /// `Init`/`Step`/`CallOptional`: personality[name](view, memory) with `budget` (0: the config's) -> its result
    /// converted into `out` (nil when there is no such function: `found` false, an error unless `optional`).
    pub fn entry(
        &mut self,
        name: &CStr,
        optional: bool,
        view: &Value,
        budget: i64,
        out: &mut Value,
        found: &mut bool,
    ) -> bool {
        *out = Value::Nil;
        *found = false;
        if !self.is_open() {
            return self.no_state();
        }
        let (personality, mut what, saved, check_mem) = {
            let h = self.host_mut();
            let p = h.personality;
            let what = module_bytes(&h.module).to_vec();
            let saved = h.config.budget;
            if budget > 0 {
                h.config.budget = budget;
            }
            (p, what, saved, h.config.check_memory)
        };
        if personality == LUA_NOREF || personality == LUA_REFNIL {
            self.host_mut().config.budget = saved;
            return self.fail(Status::NotLoaded, b"no personality loaded".to_vec());
        }
        let mut j = Job::new(JobKind::Entry);
        j.text = name.as_ptr();
        j.optional = optional;
        j.value = std::ptr::from_ref(view);
        what.push(b'.');
        what.extend_from_slice(name.to_bytes());
        let ok = self.call(&mut j, Some(out), &what);
        self.host_mut().config.budget = saved;
        if !ok {
            return false;
        }
        *found = j.found;
        if !j.found {
            *out = Value::Nil;
        }
        !check_mem || self.check_memory()
    }

    /// `Run`: a chunk of source text (mode "t") with the budget -> its first result.
    pub fn run(&mut self, source: &[u8], name: &CStr, out: &mut Value) -> bool {
        *out = Value::Nil;
        if !self.is_open() {
            return self.no_state();
        }
        let mut chunk = b"=".to_vec();
        chunk.extend_from_slice(name.to_bytes_with_nul());
        let mut j = Job::new(JobKind::Run);
        j.text = source.as_ptr().cast();
        j.len = source.len();
        j.chunk = chunk.as_ptr().cast();
        self.call(&mut j, Some(out), name.to_bytes())
    }

    #[inline(always)]
    fn ctx(&self) -> LuaCtx<'_> {
        // SAFETY: `self.host().l` is open and owned by `self`.
        unsafe { LuaCtx::from_raw(self.host().l) }
    }

    /// `GetMemory`: the memory table converted.
    pub fn get_memory(&mut self) -> Option<Value> {
        if !self.is_open() {
            self.no_state();
            return None;
        }
        let memory = {
            let h = self.host_mut();
            h.status = Status::Ok;
            h.error.clear();
            h.memory
        };
        let ctx = self.ctx();
        let base = ctx.get_top();
        ctx.raw_geti(LUA_REGISTRYINDEX, memory as i64);
        let mut c = Converter::new(ctx, b"memory");
        let v = c.convert(-1);
        ctx.set_top(base);
        if v.is_none() {
            self.fail(Status::BadValue, c.error);
        }
        v
    }

    /// After a step under `check_memory`: `get_memory`'s answer and status without building the value.
    fn check_memory(&mut self) -> bool {
        if self.is_open() {
            let memory = self.host().memory;
            let ctx = self.ctx();
            let base = ctx.get_top();
            ctx.raw_geti(LUA_REGISTRYINDEX, memory as i64);
            let mut c = Converter::new(ctx, b"");
            let ok = c.check(-1);
            ctx.set_top(base);
            if ok {
                let h = self.host_mut();
                h.status = Status::Ok;
                h.error.clear();
                return true;
            }
        }
        self.get_memory().is_some()
    }

    /// `SaveMemory`: "EELM", version 1, the RNG state as u64 LE, the memory table's bytes.
    pub fn save_memory(&mut self, out: &mut Vec<u8>) -> bool {
        out.clear();
        let Some(memory) = self.get_memory() else { return false };
        out.extend_from_slice(MEMORY_MAGIC);
        out.push(MEMORY_VERSION);
        out.extend_from_slice(&self.rng_state().to_le_bytes());
        lua_value::encode(&memory, out);
        true
    }

    /// `RestoreMemory`: the memory and the RNG state back from [`save_memory`]'s bytes (a loaded game: after the
    /// personality's load, instead of its init).
    pub fn restore_memory(&mut self, b: &[u8]) -> bool {
        if !self.is_open() {
            return self.no_state();
        }
        let mut at = 5;
        let rng = if b.len() < 5 || &b[..4] != MEMORY_MAGIC || b[4] != MEMORY_VERSION {
            None
        } else {
            lua_value::get_u64(b, &mut at)
        };
        let Some(rng) = rng else {
            return self.fail(Status::BadValue, b"memory: not an EELM version 1 block".to_vec());
        };
        let memory = match lua_value::decode(b, &mut at) {
            Ok(v) => v,
            Err(e) => return self.fail(Status::BadValue, joined(b"memory", e.as_bytes())),
        };
        if at != b.len() {
            return self.fail(Status::BadValue, b"memory: bytes after the table".to_vec());
        }
        if !matches!(memory, Value::Map(_) | Value::Array(_)) {
            return self.fail(Status::BadValue, b"memory: not a table".to_vec());
        }
        let mut j = Job::new(JobKind::Restore);
        j.value = std::ptr::from_ref(&memory);
        if !self.call(&mut j, None, b"restore memory") {
            return false;
        }
        self.host_mut().rng = rng;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::golden_lua::{gen_value, set, text, Gen, GOLDEN};
    use std::cell::RefCell;
    use std::path::PathBuf;

    thread_local! {
        static PRINTED: RefCell<Vec<Vec<u8>>> = const { RefCell::new(Vec::new()) };
    }

    fn capture(_: *mut c_void, text: &CStr) {
        PRINTED.with(|p| p.borrow_mut().push(text.to_bytes().to_vec()));
    }

    unsafe extern "C-unwind" fn lua_cost(l: *mut lua_State) -> c_int {
        let ctx = LuaCtx::from_raw(l);
        ctx.charge(luaL_checkinteger(l, 1));
        ctx.push_integer(7);
        1
    }

    // ai.used as the bindings register it (EECPNextUnits.cpp LuaUsed)
    unsafe extern "C-unwind" fn lua_used_now(l: *mut lua_State) -> c_int {
        used_binding(LuaCtx::from_raw(l))
    }

    fn open_test(l: LuaCtx<'_>, _: *mut c_void) {
        l.push_cfunction(lua_cost);
        l.set_field(-2, c"cost");
        l.push_cfunction(lua_used_now);
        l.set_field(-2, c"used");
    }

    fn make_reader(folder: PathBuf) -> ReadFn {
        Box::new(move |path: &str| {
            let rel = path.replace('\\', "/");
            std::fs::read(folder.join(rel)).ok()
        })
    }

    fn s(t: &str) -> Value {
        Value::Str(t.as_bytes().to_vec())
    }

    fn view(mode: &str) -> Value {
        let mut v = Vec::new();
        set(&mut v, OwnedKey::Str(b"mode".to_vec()), s(mode));
        let key = |t: &str| OwnedKey::Str(t.as_bytes().to_vec());
        match mode {
            "echo" => {
                let mut p = Vec::new();
                set(&mut p, key("name"), Value::Str(b"a\0b".to_vec()));
                set(&mut p, key("big"), Value::Int(i64::MIN));
                set(&mut p, key("flag"), Value::Bool(false));
                let mut l: Vec<Value> = (0..5).map(|i| Value::Int(i * 10)).collect();
                l.push(Value::Nil);
                l.push(Value::Int(7));
                set(&mut p, key("list"), Value::Array(l));
                let mut u = Vec::new();
                set(&mut u, OwnedKey::Int(1007), s("clubman"));
                set(&mut u, OwnedKey::Int(-3), s("tower"));
                set(&mut u, key("nil"), Value::Nil);
                set(&mut p, key("units"), Value::Map(u));
                set(&mut p, key("empty"), Value::Map(Vec::new()));
                set(&mut p, key("emptya"), Value::Array(Vec::new()));
                set(&mut v, key("payload"), Value::Map(p));
            }
            "keys" => {
                let mut p = Vec::new();
                set(&mut p, key("zeta"), Value::Int(1));
                set(&mut p, OwnedKey::Int(40), Value::Int(1));
                set(&mut p, key("alpha"), Value::Int(1));
                set(&mut v, key("payload"), Value::Map(p));
            }
            "big" => {
                let mut g = Gen(77);
                set(&mut v, key("payload"), Value::Array((0..300).map(|_| gen_value(&mut g, 0)).collect()));
            }
            _ => {}
        }
        Value::Map(v)
    }

    fn c_text(b: &[u8]) -> String {
        // as the driver's printf("%s"): up to the first NUL
        let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
        String::from_utf8_lossy(&b[..end]).into_owned()
    }

    fn report(out: &mut Vec<String>, hr: &LuaHost, what: &str, ok: bool, result: Option<&Value>) {
        let mut line = format!(
            "{what} -> {} status={} instr={} mem={} peak={} rng={}",
            if ok { "ok" } else { "FAIL" },
            status_name(hr.status() as u32).to_str().unwrap(),
            hr.used(),
            hr.memory_used(),
            hr.memory_peak(),
            hr.rng_state()
        );
        if let Some(r) = result {
            line += &format!(" result={}", text(r));
        }
        out.extend(line.split('\n').map(str::to_string));
        if !hr.error().is_empty() {
            out.extend(format!("  error: {}", c_text(hr.error())).split('\n').map(str::to_string));
        }
        PRINTED.with(|p| {
            for t in p.borrow_mut().drain(..) {
                out.extend(format!("  print: {}", c_text(&t)).split('\n').map(str::to_string));
            }
        });
    }

    fn hex(b: &[u8]) -> String {
        b.iter().map(|c| format!("{c:02x}")).collect()
    }

    /// golden_lua.txt's part B: the driver's commands (chunks.txt) on the Rust state.
    fn part_b(chunks: &str, folder: &std::path::Path) -> Vec<String> {
        let mut out = vec!["== part B".to_string()];
        let lines: Vec<&str> = chunks.lines().collect();
        let mut h: Option<LuaHost> = None;
        let mut saved: Vec<u8> = Vec::new();
        let mut i = 0;
        while i < lines.len() {
            let l = lines[i];
            i += 1;
            if l.is_empty() || l.starts_with('#') {
                continue;
            }
            let words: Vec<&str> = l.split_whitespace().collect();
            let num = |k: usize| words.get(k).map(|w| w.parse::<i64>().unwrap()).unwrap_or(0);
            match words[0] {
                "new" => {
                    let flags = num(5);
                    let config = Config {
                        seed: num(1) as u64,
                        budget: num(2),
                        memory_limit: num(3) as usize,
                        check_memory: num(4) != 0,
                        read: if flags & 2 != 0 { None } else { Some(make_reader(folder.to_path_buf())) },
                        write: if flags & 4 != 0 { None } else { Some(capture) },
                        write_context: ptr::null_mut(),
                        open: if flags & 1 != 0 { Some(open_test) } else { None },
                        open_context: ptr::null_mut(),
                    };
                    let host = LuaHost::new(config);
                    out.push(format!("new {} open={}", &l[4..], host.is_open() as i32));
                    report(&mut out, &host, "new", host.is_open(), None);
                    h = Some(host);
                }
                "run" => {
                    let host = h.as_mut().unwrap();
                    let name = std::ffi::CString::new(words[1]).unwrap();
                    let mut src = String::new();
                    while lines[i] != "end" {
                        src += lines[i];
                        src += "\n";
                        i += 1;
                    }
                    i += 1;
                    let mut r = Value::Nil;
                    // EECPLuaState::Run takes a C string (strlen)
                    let len = src.bytes().position(|c| c == 0).unwrap_or(src.len());
                    let ok = host.run(&src.as_bytes()[..len], &name, &mut r);
                    report(&mut out, host, &format!("run {}", words[1]), ok, Some(&r));
                }
                "load" => {
                    let host = h.as_mut().unwrap();
                    let m = std::ffi::CString::new(words[1]).unwrap();
                    let ok = host.load(Some(&m), false);
                    report(&mut out, host, l, ok, None);
                }
                "reload" => {
                    let host = h.as_mut().unwrap();
                    let ok = host.load(None, true);
                    report(&mut out, host, l, ok, None);
                }
                "init" | "step" => {
                    let host = h.as_mut().unwrap();
                    let v = view(words[1]);
                    let mut o = Value::Nil;
                    let mut found = false;
                    let name = if words[0] == "init" { c"init" } else { c"step" };
                    let ok = host.entry(name, words[0] == "init", &v, 0, &mut o, &mut found);
                    report(&mut out, host, l, ok, Some(&o));
                }
                "opt" => {
                    let host = h.as_mut().unwrap();
                    let v = view(words[2]);
                    let name = std::ffi::CString::new(words[1]).unwrap();
                    let mut o = Value::Nil;
                    let mut found = true;
                    let ok = host.entry(&name, true, &v, num(3), &mut o, &mut found);
                    report(&mut out, host, &format!("{l}{}", if found { " found" } else { " notfound" }), ok, Some(&o));
                }
                "save" => {
                    let host = h.as_mut().unwrap();
                    let mut b = Vec::new();
                    let ok = host.save_memory(&mut b);
                    if !ok {
                        b.clear();
                    }
                    report(&mut out, host, l, ok, None);
                    out.push(format!("  bytes {} {}", b.len(), hex(&b)));
                    if ok {
                        saved = b;
                    }
                }
                "restore" => {
                    let host = h.as_mut().unwrap();
                    let (k, n) = (num(1), num(2) as usize);
                    let mut b = saved.clone();
                    if k == 1 {
                        b.truncate(n);
                    } else if k == 2 {
                        b.push(b'x');
                    } else if k == 3 && n < b.len() {
                        b[n] ^= 0x41;
                    }
                    let ok = host.restore_memory(&b);
                    report(&mut out, host, l, ok, None);
                }
                "getmem" => {
                    let host = h.as_mut().unwrap();
                    let m = host.get_memory();
                    let ok = m.is_some();
                    report(&mut out, host, l, ok, Some(m.as_ref().unwrap_or(&Value::Nil)));
                }
                "rand" => out.push(format!("rand {}", h.as_mut().unwrap().random())),
                _ => out.push(format!("unknown command {l}")),
            }
        }
        out
    }

    #[test]
    fn part_b_as_the_cpp() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ai/test_lua");
        let got = part_b(include_str!("golden_lua_chunks.txt"), &root);
        let all: Vec<&str> = GOLDEN.lines().collect();
        let start = all.iter().position(|l| *l == "== part B").unwrap();
        let end = all.iter().position(|l| l.starts_with("status 0 ")).unwrap();
        let want = &all[start..end];
        if std::env::var_os("EE_LUA_GOLDEN_WRITE").is_some() {
            // a declared re-baseline (another Lua version): part B replaced by this run's lines
            let lines: Vec<&str> = all[..start]
                .iter()
                .copied()
                .chain(got.iter().map(String::as_str))
                .chain(all[end..].iter().copied())
                .collect();
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ai/golden_lua.txt");
            std::fs::write(
                path,
                lines.join(
                    "
",
                ) + "
",
            )
            .unwrap();
            return;
        }
        for (i, (g, w)) in got.iter().zip(want).enumerate() {
            assert_eq!(g, w, "part B line {}", i + 1);
        }
        assert_eq!(got.len(), want.len());
        for (i, l) in all[end..].iter().enumerate() {
            let name = status_name(i as u32).to_str().unwrap();
            assert_eq!(*l, format!("status {i} {name}"));
        }
    }

    #[test]
    fn module_names_and_paths() {
        assert!(module_name(b"lib.util") && module_name(&[b'a'; 96]) && !module_name(&[b'a'; 97]));
        for bad in [&b""[..], b".a", b"a.", b"a..b", b"a/b", b"a\\b", b"C:", b"a-b"] {
            assert!(!module_name(bad));
        }
        let (p, c) = module_paths(b"lib.deep.x");
        assert_eq!(CStr::from_bytes_until_nul(&p).unwrap().to_bytes(), b"ai\\lib\\deep\\x.lua");
        assert_eq!(CStr::from_bytes_until_nul(&c).unwrap().to_bytes(), b"@ai/lib/deep/x.lua");
    }

    #[test]
    fn luaconf_facts() {
        // what the host's own code assumes of Lua 5.5's luaconf.h (mlua-sys's constants)
        assert_eq!(LUA_REGISTRYINDEX, -(i32::MAX / 2 + 1000));
        assert_eq!(LUAL_BUFFERSIZE, 1024);
        assert_eq!(std::mem::size_of::<luaL_Buffer>(), 4 * 8 + 1024);
        assert_eq!(LUA_MASKCOUNT, 8);
        assert_eq!((LUA_NOREF, LUA_REFNIL), (-2, -1));
        assert_eq!(std::mem::size_of::<SortEntry>(), 40);
        assert_eq!(std::mem::size_of::<lua_Integer>(), 8);
    }
}

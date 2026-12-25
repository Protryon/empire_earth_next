//! The computer player's Lua runtime (`ee/EECPLua.h`, `EECPLuaState`'s body): one sandboxed, deterministic Lua 5.5
//! state per computer player, through `lua_api` (`mlua-sys`'s types and constants, `lua55` + `vendored`: Lua 5.5
//! compiled unmodified from the `lua-src` crate; the functions declared `extern "C"`, see there).
//!
//! Determinism (lockstep: every peer and every run computes the same; docs/progress/lua.md). The Lua is unmodified,
//! so what its build leaves to chance is fixed here:
//!   - the string hash seed is [`HASH_SEED`] (`lua_newstate`'s argument since 5.5; `luaL_newstate` would take the
//!     time and an address, and `pairs` over string keys would differ between runs);
//!   - patterns and `table.move` are charged by their work (`ee_lua::limits`), which no instruction shows;
//!   - `table.sort` is `ee_lua::sort`'s (the library's picks a pivot from the time after an unbalanced partition);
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

use std::cell::{Ref, RefCell, RefMut};
use std::ffi::{c_void, CStr, CString};
use std::rc::Rc;
#[cfg(test)]
use std::sync::{Arc, Mutex};

use crate::ai::lua_api::*;

use crate::ai::lua_value::{self, Key, Kind, OwnedKey, Tree, Value, MAX_DEPTH};
use crate::ai::next_value::StepView;

/// The string hash seed of every state (`lua_newstate`): fixed, so that a table's iteration order is the same in
/// every run and on every peer.
const HASH_SEED: u32 = 0x5eed_5eed;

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

/// A line of script output (print), with the owner of the call that printed it.
pub(crate) type WriteFn = std::sync::Arc<dyn Fn(Option<&BindingOwner>, &CStr) + Send + Sync>;
/// The extension's setup (`EECPLuaConfig::mOpen`): called with the `ai` table on top; may raise a Lua error.
pub(crate) type OpenFn = fn(l: LuaCtx<'_>, player: super::CpHandle);
/// Script file reader: given a game-relative path, returns the file bytes if present.
pub type ReadFn = Box<dyn FnMut(&str) -> Option<Vec<u8>> + Send>;

/// The World's owner, lent to a VM for one call. The VM belongs to the World and keeps no owner between calls.
#[derive(Clone)]
pub(crate) enum BindingOwner {
    Game(&'static dyn crate::world::game_hooks::GameWorld),
    Standalone(std::rc::Weak<crate::world::game_hooks::WorldStore>),
}

impl BindingOwner {
    pub(super) fn owner(&self) -> &dyn crate::world::game_hooks::GameWorld {
        match self {
            Self::Game(owner) => *owner,
            Self::Standalone(store) => store,
        }
    }
}

/// What the state is made with (`EECPLuaConfig`).
pub struct Config {
    /// The services associated with this script, shared with its simulation world.
    pub session: std::sync::Arc<crate::ai::Session>,
    pub seed: u64,
    pub memory_limit: usize,
    pub budget: i64,
    pub read: Option<ReadFn>,
    pub(crate) write: Option<WriteFn>,
    /// Fail an entry that leaves more than plain data in the memory; `micro` leaves that to the next step. The tests'
    /// setting: a game looks itself, at the steps `NextState::memory_check_due` names.
    pub check_memory: bool,
    /// Only gameplay scripts install world bindings. Save checks and
    /// standalone replay interpreters never inherit another state's world.
    pub(crate) world: Option<crate::world::view::WorldPublication>,
    /// The seat's own bindings, and the seat they act for.
    pub(crate) open: Option<(OpenFn, super::CpHandle)>,
}

/// The read token and owner are borrowed together by each unit binding.
pub(super) type VmBinding = (crate::world::WorldRead<'static>, BindingOwner);

/// Keep the transferable publication in the VM. Read tokens belong to the executing thread.
struct AllocState {
    world: Option<crate::world::view::WorldPublication>,
    host: RefCell<Host>,
}

/// The mutable part of a single Lua state, shared only with that state's callbacks.
struct Host {
    #[cfg(test)]
    replay_output: String,
    config: Config,
    rng: u64,
    used: i64,
    over_budget: bool,
    personality: i32,
    memory: i32,
    /// the personality's module name, NUL-terminated (empty: none)
    module: Vec<u8>,
    status: Status,
    no_file: bool,
    syntax: bool,
    job_found: bool,
    #[cfg(not(test))]
    player_teams: Option<std::sync::Arc<crate::app::teams::Teams>>,
    #[cfg(not(test))]
    installed_time: Option<i32>,
}

/// Owning handle to a sandboxed Lua 5.5 state (`EECPLuaState`).
pub struct LuaHost {
    alloc: Vm<AllocState>,
    error: Vec<u8>,
}

impl std::fmt::Debug for LuaHost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LuaHost").finish_non_exhaustive()
    }
}

impl Drop for LuaHost {
    fn drop(&mut self) {
        self.close();
    }
}

// ---- the jobs a protected call runs

#[derive(Clone, Copy, PartialEq, Eq)]
enum JobKind {
    Setup,
    Require,
    Entry,
    #[cfg(test)]
    Run,
    Restore,
}

/// What an entry point is called with (its first argument).
#[derive(Clone)]
pub enum Input {
    Value(Rc<Value>),
    /// Written straight into the script's tables: a step's view is large, and nothing else reads it as a tree.
    View(Rc<StepView>),
}

impl Input {
    fn push(&self, l: LuaCtx<'_>) {
        match self {
            Input::Value(value) => push_value(l, value, 0),
            Input::View(view) => view.push(l),
        }
    }
}

/// A protected call's work. The caller owns it and lends it to the call ([`Vm::pcall_with`]), so that nothing with a
/// destructor is on a stack that a Lua error can skip.
struct Job {
    kind: JobKind,
    text: CString,
    #[cfg(test)]
    source: Vec<u8>,
    #[cfg(test)]
    chunk: CString,
    value: Option<Input>,
    reset: bool,
    optional: bool,
    binding: Option<VmBinding>,
}

impl Job {
    fn new(kind: JobKind) -> Job {
        Job {
            kind,
            text: CString::default(),
            #[cfg(test)]
            source: Vec::new(),
            #[cfg(test)]
            chunk: CString::default(),
            value: None,
            reset: false,
            optional: false,
            binding: None,
        }
    }
}

const LOADED_KEY: &CStr = c"ee.ai.loaded"; // registry: module name -> its value (false while loading)

/// Release the host borrow before invoking any service (which can call back
/// into the host). Callers must drop the clone before any Lua operation that can raise.
pub(crate) fn session(l: LuaCtx<'_>) -> std::sync::Arc<crate::ai::Session> {
    with_host(l, |h| h.config.session.clone())
}

/// Copied for the current dispatch. Only a headerless installed script
/// can use this input. A published game still reads its live clock.
#[cfg(not(test))]
pub(super) fn installed_time(l: LuaCtx<'_>) -> i32 {
    with_host(l, |h| h.installed_time.expect("admitted standalone script"))
}

/// Keep ownership in the VM while a large ai.players() result is pushed.
/// An allocation error can skip the binding's normal return via longjmp.
#[cfg(not(test))]
pub(super) fn stage_player_teams(l: LuaCtx<'_>, teams: Option<std::sync::Arc<crate::app::teams::Teams>>) {
    with_host(l, |h| h.player_teams = teams);
}

#[cfg(not(test))]
pub(super) fn player_allies(
    l: LuaCtx<'_>,
    player: crate::ids::PlayerId,
    present: &[bool; crate::world::view::EE_WORLD_PLAYER_SLOTS],
    skip: usize,
) -> crate::app::teams_ffi::Allies {
    with_host(l, |h| {
        let teams = h.player_teams.as_ref().expect("extended player table");
        crate::app::teams_ffi::Allies::read(teams, player, present, skip)
    })
}

/// Only borrowed handles cross a Lua call. No guard or Arc is left on the
/// stack if a binding raises. Neither reference may escape this callback.
pub(super) fn with_bindings<R>(
    l: LuaCtx<'_>,
    f: impl for<'a> FnOnce(LuaCtx<'a>, &'a crate::world::WorldRead<'static>) -> R,
) -> R {
    l.with_job_data::<Job, _>(|job| {
        let binding = job.binding.as_ref().expect("unit binding requires gameplay");
        f(l.bind(binding), &binding.0)
    })
}

/// Borrow only for the duration of a callback operation. Never carry the guard across a raise.
fn with_host<R>(l: LuaCtx<'_>, f: impl FnOnce(&mut Host) -> R) -> R {
    with_alloc(l, |alloc| f(&mut alloc.host.borrow_mut()))
}

fn with_alloc<R>(l: LuaCtx<'_>, f: impl FnOnce(&AllocState) -> R) -> R {
    f(l.host::<AllocState>())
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
}

// ---- the runtime's Lua functions (no value with a destructor in any of them)

const CB_TOSTRING: usize = 0;
const CB_PRINT: usize = 1;
const CB_FORMAT: usize = 2;
const CB_SETMETATABLE: usize = 3;
const CB_EACH_NEXT: usize = 4;
const CB_EACH: usize = 5;
const CB_KEYS: usize = 6;
const CB_RANDOM: usize = 7;
const CB_REQUIRE: usize = 8;
const CB_PANIC: usize = 9;
const CB_MESSAGE: usize = 10;
const CB_RUN_JOB: usize = 11;
const CB_TABLE_SORT: usize = 12;

const HOST_CBS: &[fn(LuaCtx<'_>) -> i32] = &[
    lua_tostring_fn,
    lua_print,
    lua_format,
    lua_setmetatable_fn,
    lua_each_next,
    lua_each,
    lua_keys,
    lua_random,
    lua_require,
    lua_panic,
    lua_message,
    run_job,
    |l| ee_lua::sort::table_sort(*l),
];

struct HostCb<const K: usize>;
impl<const K: usize> Callback for HostCb<K> {
    fn invoke(l: Context<'_>) -> i32 {
        HOST_CBS[K](LuaCtx::new(l))
    }
}

/// tostring without addresses: a table, function or userdata without __tostring is its type's name.
fn deterministic_tostring<'a>(l: LuaCtx<'a>, index: i32) -> Option<&'a CStr> {
    let index = l.abs_index(index);
    match l.type_of(index) {
        LUA_TTABLE | LUA_TFUNCTION | LUA_TUSERDATA | LUA_TLIGHTUSERDATA | LUA_TTHREAD => {
            if l.get_metafield(index, c"__tostring") == LUA_TNIL {
                l.push_cstr(l.type_name(l.type_of(index)));
                return l.to_cstr(-1);
            }
            l.pop(1);
        }
        LUA_TNUMBER if !l.is_integer(index) => {
            if let Some(text) = non_finite_text(l.to_number(index)) {
                l.push_cstr(text);
                return l.to_cstr(-1);
            }
        }
        _ => {}
    }
    l.tolstring_aux(index)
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

fn lua_tostring_fn(ctx: LuaCtx<'_>) -> i32 {
    ctx.check_any(1);
    deterministic_tostring(ctx, 1);
    1
}

fn lua_print(ctx: LuaCtx<'_>) -> i32 {
    let n = ctx.get_top();
    for i in 1..=n {
        deterministic_tostring(ctx, i);
        ctx.replace(i);
    }
    ctx.join_tabs(n);
    // Finish the potentially raising Lua calls before cloning the writer.
    // Release the host borrow before calling it, so a writer can run another script.
    let Some(text) = ctx.to_cstr(-1) else { return 0 };
    if let Some(write) = with_host(ctx, |h| h.config.write.clone()) {
        ctx.with_job_data::<Job, _>(|job| write(job.binding.as_ref().map(|(_, owner)| owner), text));
    }
    0
}

/// string.format, refusing what prints differently per platform: %p (an address), %a (hex floats), %q of a float
/// (hex floats too) and a non-finite float in a float conversion. %s of a table and the like prints its type's name.
/// (The original's `strchr` tests also match the terminating NUL: a NUL counts as a flag and as a float conversion.)
fn lua_format(ctx: LuaCtx<'_>) -> i32 {
    const FLAGS: &[u8] = b"-+ #0123456789.\0";
    const FLOATS: &[u8] = b"eEfFgG\0";
    let f = ctx.check_bytes(1);
    let n = f.len();
    let mut argument: i32 = 1;
    let mut i = 0usize;
    while i < n {
        if f[i] != b'%' {
            i += 1;
            continue;
        }
        i += 1;
        if i < n && f[i] == b'%' {
            i += 1;
            continue;
        }
        while i < n && FLAGS.contains(&f[i]) {
            i += 1;
        }
        if i >= n {
            break;
        }
        let c = f[i];
        argument += 1;
        if c == b'p' {
            return ctx.error_msg(c"string.format: %p prints an address");
        }
        if c == b'a' || c == b'A' {
            return ctx.error_char(c"string.format: %%%c differs between platforms", c);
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
            return ctx.error_msg(c"string.format: %q of a float differs between platforms");
        }
        if FLOATS.contains(&c) && ctx.type_of(argument) == LUA_TNUMBER {
            let v = ctx.to_number(argument);
            #[allow(clippy::eq_op)]
            if v.is_nan() || v - v != 0.0 {
                return ctx.error_char(c"string.format: %%%c of nan or inf differs between platforms", c);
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
fn lua_setmetatable_fn(ctx: LuaCtx<'_>) -> i32 {
    if ctx.is_table(2) {
        for name in [c"__gc", c"__mode"] {
            ctx.push_cstr(name);
            if ctx.raw_get(2) != LUA_TNIL {
                return ctx.error_cstr(
                    c"setmetatable: %s is not allowed (the collector's timing is not deterministic)",
                    name,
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
            l.error_cstr(c"each: a %s key (keys are integers or strings)", l.type_name(t));
        }
        l.push_value(-1);
        n += 1;
        l.raw_seti(keys, n);
    }
    let count = n as usize;
    // Reserve the same userdata size the C++ SortEntry array (40 bytes/entry) allocated so Lua's allocator byte count
    // and GC pacing stay the same as in the C++ game.
    l.reserve_userdata(count * 40);
    let entries = l.alloc_slice((0..count).map(|i| {
        let i = i as i64 + 1;
        l.raw_geti(keys, i);
        let key = match l.type_of(-1) {
            LUA_TSTRING => Key::Str(l.to_bytes(-1).unwrap_or(&[])),
            _ => Key::Int(l.to_integer(-1)),
        };
        l.pop(1);
        (key, i)
    }));
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    l.create_table(n as i32, 0);
    for (i, &(_, idx)) in entries.iter().enumerate() {
        l.raw_geti(keys, idx);
        l.raw_seti(-2, i as i64 + 1);
    }
    l.replace(keys); // the sorted array in the keys' place
    l.set_top(keys);
}

fn lua_each_next(ctx: LuaCtx<'_>) -> i32 {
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
fn lua_each(ctx: LuaCtx<'_>) -> i32 {
    ctx.check_type(1, LUA_TTABLE);
    ctx.set_top(1);
    push_sorted_keys(ctx, 1);
    ctx.push_integer(0);
    ctx.push_cclosure(Function::new::<HostCb<CB_EACH_NEXT>>(), 3);
    1
}

fn lua_keys(ctx: LuaCtx<'_>) -> i32 {
    ctx.check_type(1, LUA_TTABLE);
    ctx.set_top(1);
    push_sorted_keys(ctx, 1);
    1
}

/// ai.random(n): 1..n; ai.random(lo, hi): lo..hi (uniform: rejection sampling).
fn lua_random(ctx: LuaCtx<'_>) -> i32 {
    let (lo, hi) = if ctx.get_top() >= 2 {
        let lo = ctx.check_integer(1);
        (lo, ctx.check_integer(2))
    } else {
        (1, ctx.check_integer(1))
    };
    if lo > hi {
        ctx.arg_error(if ctx.get_top() >= 2 { 2 } else { 1 }, c"interval is empty");
    }
    let range = (hi as u64).wrapping_sub(lo as u64).wrapping_add(1); // 0: the whole 64-bit range
    let x = with_host(ctx, |h| {
        let mut x = lua_value::splitmix(&mut h.rng);
        if range != 0 {
            let threshold = 0u64.wrapping_sub(range) % range; // 2^64 mod range: the draws below it are biased
            while x < threshold {
                x = lua_value::splitmix(&mut h.rng);
            }
            x %= range;
        }
        x
    });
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
fn load_module(l: LuaCtx<'_>, path: &CStr, chunk: &CStr) -> i32 {
    let bytes = with_host(l, |h| {
        let reader = h.config.read.as_mut()?;
        let path_str = path.to_str().ok()?;
        reader(path_str)
    });
    let Some(text) = bytes else {
        return -1;
    };
    l.load_buffer_text(&text, chunk)
}

/// require(name): Data/ai/<name with dots as folders>.lua, loaded once per state.
fn lua_require(ctx: LuaCtx<'_>) -> i32 {
    let name = ctx.check_cstr(1);
    ctx.set_top(1);
    if !module_name(name.to_bytes()) {
        with_host(ctx, |h| h.no_file = true);
        return ctx.error_cstr(
            c"require: '%s' is not a module name (letters, digits, _ and dots: Data/ai/a/b.lua is 'a.b')",
            name,
        );
    }
    ctx.get_field(LUA_REGISTRYINDEX, LOADED_KEY); // 2
    ctx.get_field(2, name);
    if ctx.to_boolean(-1) {
        return 1;
    }
    if ctx.type_of(-1) == LUA_TBOOLEAN {
        return ctx.error_cstr(c"require: '%s' requires itself", name);
    }
    ctx.pop(1);
    let (path, chunk) = module_paths(name.to_bytes());
    let path_cstr = CStr::from_bytes_until_nul(&path).unwrap_or(c"");
    let chunk_cstr = CStr::from_bytes_until_nul(&chunk).unwrap_or(c"");
    let status = load_module(ctx, path_cstr, chunk_cstr);
    if status == -1 {
        with_host(ctx, |h| h.no_file = true);
        let display = CStr::from_bytes_until_nul(&chunk[1..]).unwrap_or(c"");
        return ctx.error_cstr2(c"require: no module '%s' (Data/%s)", name, display);
    }
    if status != LUA_OK {
        with_host(ctx, |h| h.syntax = status == LUA_ERRSYNTAX);
        ctx.error();
    }
    ctx.push_boolean(false); // loading
    ctx.set_field(2, name);
    ctx.push_value(1);
    if ctx.pcall(1, 1, 0) != LUA_OK {
        ctx.push_nil();
        ctx.set_field(2, name);
        ctx.error();
    }
    if ctx.is_nil(-1) {
        ctx.pop(1);
        ctx.push_boolean(true);
    }
    ctx.push_value(-1);
    ctx.set_field(2, name);
    1
}

struct BudgetHook;
impl Callback for BudgetHook {
    fn invoke(l: Context<'_>) -> i32 {
        let ctx = LuaCtx::new(l);
        with_host(ctx, |h| h.used += HOOK_STEP);
        over_budget(ctx);
        0
    }
}

/// Over the budget: raises, and keeps raising at every instruction, so that a script's pcall cannot swallow it.
pub(super) fn over_budget(l: LuaCtx<'_>) {
    let action = with_host(l, |h| {
        if h.over_budget || h.used > h.config.budget {
            let arm = !h.over_budget;
            h.over_budget = true;
            Some((arm, h.config.budget))
        } else {
            None
        }
    });
    if let Some((arm, budget)) = action {
        if arm {
            l.set_hook(Some(Hook::new::<BudgetHook>()), LUA_MASKCOUNT, 1);
        }
        l.error_int(c"instruction budget exceeded (%I instructions)", budget);
    }
}

/// `ai.used()`: pushes the call's count so far and its budget -> 2.
pub(crate) fn used_binding(l: LuaCtx<'_>) -> i32 {
    let (used, budget) = with_host(l, |h| (h.used, h.config.budget));
    l.push_integer(used);
    l.push_integer(budget);
    2
}

/// Debit the call without raising through a world edit. A denied binding
/// still has to mark its player as used before reporting the Lua error.
pub(super) fn debit(l: LuaCtx<'_>, amount: i64) -> bool {
    with_host(l, |h| {
        h.used += amount.max(0);
        !h.over_budget && h.used <= h.config.budget
    })
}

/// A C function's cost in instruction equivalents.
pub(crate) fn charge(l: LuaCtx<'_>, amount: i64) {
    if !debit(l, amount) {
        over_budget(l);
    }
}

/// The library's functions that can work long within one instruction are charged by their work.
struct Work;
impl ee_lua::limits::Meter for Work {
    fn charge(l: Context<'_>, instructions: u64) {
        charge(LuaCtx::new(l), instructions as i64);
    }
}

fn lua_panic(ctx: LuaCtx<'_>) -> i32 {
    let text = ctx.to_cstr(-1).map_or("?".into(), CStr::to_string_lossy);
    eprintln!("EECPLua: unprotected Lua error: {text}");
    std::process::abort();
}

/// The message handler: the error as text (no addresses) with a traceback.
fn lua_message(ctx: LuaCtx<'_>) -> i32 {
    let m = if ctx.type_of(1) == LUA_TSTRING { ctx.to_cstr(1) } else { deterministic_tostring(ctx, 1) };
    ctx.traceback_self(m, 1);
    1
}

// ---- the protected calls

const BASE_REMOVED: [&CStr; 5] = [c"dofile", c"loadfile", c"load", c"collectgarbage", c"warn"];
const STRING_REMOVED: [&CStr; 4] = [c"dump", c"pack", c"packsize", c"unpack"];
const MATH_REMOVED: [&CStr; 10] =
    [c"random", c"randomseed", c"sin", c"cos", c"tan", c"asin", c"acos", c"atan", c"exp", c"log"];

fn setup(l: LuaCtx<'_>) {
    l.requiref(c"_G", Function::BASE, true);
    l.requiref(c"table", Function::TABLE, true);
    l.requiref(c"string", Function::STRING, true);
    l.requiref(c"math", Function::MATH, true);
    l.requiref(c"utf8", Function::UTF8, true);
    l.set_top(0);
    l.push_global_table(); // 1
    for n in BASE_REMOVED {
        l.push_nil();
        l.set_field(1, n);
    }
    l.push_cfunction(Function::new::<HostCb<CB_PRINT>>());
    l.set_field(1, c"print");
    l.push_cfunction(Function::new::<HostCb<CB_TOSTRING>>());
    l.set_field(1, c"tostring");
    l.get_field(1, c"setmetatable");
    l.push_cclosure(Function::new::<HostCb<CB_SETMETATABLE>>(), 1);
    l.set_field(1, c"setmetatable");
    l.push_cfunction(Function::new::<HostCb<CB_REQUIRE>>());
    l.set_field(1, c"require");
    l.push_cfunction(Function::new::<HostCb<CB_EACH>>());
    l.set_field(1, c"each");
    l.new_table();
    l.push_cfunction(Function::new::<HostCb<CB_RANDOM>>());
    l.set_field(-2, c"random");
    l.push_cfunction(Function::new::<HostCb<CB_KEYS>>());
    l.set_field(-2, c"keys");
    if let Some((open, player)) = with_host(l, |h| h.config.open) {
        open(l, player);
    }
    l.set_field(1, c"ai");
    l.get_field(1, c"string"); // 2 (also the strings' __index)
    for n in STRING_REMOVED {
        l.push_nil();
        l.set_field(2, n);
    }
    l.get_field(2, c"format");
    l.push_cclosure(Function::new::<HostCb<CB_FORMAT>>(), 1);
    l.set_field(2, c"format");
    l.get_field(1, c"math"); // 3
    for n in MATH_REMOVED {
        l.push_nil();
        l.set_field(3, n);
    }
    l.get_field(1, c"table"); // 4
    l.push_cfunction(Function::new::<HostCb<CB_TABLE_SORT>>());
    l.set_field(4, c"sort");
    l.set_top(0);
    ee_lua::limits::limit_library::<Work>(*l);
    l.new_table();
    l.set_field(LUA_REGISTRYINDEX, LOADED_KEY);
    l.new_table();
    let mem_ref = l.ref_registry();
    with_host(l, |h| h.memory = mem_ref);
}

fn run_job(ctx: LuaCtx<'_>) -> i32 {
    ctx.with_job_data::<Job, _>(|job| perform(ctx, job))
}

fn perform(ctx: LuaCtx<'_>, job: &Job) -> i32 {
    ctx.set_top(0);
    match job.kind {
        JobKind::Setup => {
            setup(ctx);
            0
        }
        JobKind::Require => {
            if job.reset {
                ctx.new_table();
                ctx.set_field(LUA_REGISTRYINDEX, LOADED_KEY);
            }
            ctx.push_cfunction(Function::new::<HostCb<CB_REQUIRE>>());
            ctx.push_cstr(&job.text);
            ctx.call(1, 1);
            if !ctx.is_table(1) {
                return ctx.error_cstr2(
                    c"personality '%s': the script returns a %s, not a table",
                    &job.text,
                    ctx.type_name(ctx.type_of(1)),
                );
            }
            if ctx.get_field(1, c"step") != LUA_TFUNCTION {
                return ctx.error_cstr(c"personality '%s': no step function", &job.text);
            }
            ctx.pop(1);
            let old = with_host(ctx, |h| h.personality);
            ctx.unref_registry(old);
            let new = ctx.ref_registry();
            with_host(ctx, |h| h.personality = new);
            0
        }
        JobKind::Entry => {
            let (personality, memory) = with_host(ctx, |h| (h.personality, h.memory));
            ctx.raw_geti(LUA_REGISTRYINDEX, personality as i64);
            if ctx.get_field(1, &job.text) != LUA_TFUNCTION {
                if job.optional {
                    return 0;
                }
                return ctx.error_cstr(c"the personality has no %s function", &job.text);
            }
            with_host(ctx, |h| h.job_found = true);
            match &job.value {
                Some(value) => value.push(ctx),
                None => ctx.push_nil(),
            }
            ctx.raw_geti(LUA_REGISTRYINDEX, memory as i64);
            ctx.call(2, 1);
            1
        }
        #[cfg(test)]
        JobKind::Run => {
            let status = ctx.load_buffer_text(&job.source, &job.chunk);
            if status != LUA_OK {
                with_host(ctx, |h| h.syntax = status == LUA_ERRSYNTAX);
                ctx.error();
            }
            ctx.call(0, 1);
            1
        }
        JobKind::Restore => {
            job.value.as_ref().expect("restore value").push(ctx);
            let old = with_host(ctx, |h| h.memory);
            ctx.unref_registry(old);
            let new = ctx.ref_registry();
            with_host(ctx, |h| h.memory = new);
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

/// A gameplay script keeps up to 4 MB and throws away a view and many unit records each step. Fewer collections cost
/// memory only. No script can see them: there is no `collectgarbage`, finalizer or weak table
/// (`lua_setmetatable_fn`), and at the memory limit Lua collects before it fails.
const GC_PAUSE: i32 = 600;

// ---- the state's entry points (`EECPLuaState`'s methods)

impl LuaHost {
    pub(crate) fn session(&self) -> std::sync::Arc<crate::ai::Session> {
        self.host().config.session.clone()
    }

    #[cfg(not(test))]
    pub(super) fn set_installed_time(&mut self, time: Option<i32>) {
        self.host_mut().installed_time = time;
    }

    /// The player, session and publication must still be the ones that
    /// installed the closures. Never inspect a stale Lua player upvalue.
    #[cfg(not(test))]
    pub(super) fn replay_matches(&self, world: &crate::World, player: super::CpHandle) -> bool {
        let Some(token) = &self.alloc.world else { return false };
        let host = self.host();
        std::sync::Arc::ptr_eq(&host.config.session, world.ai_session())
            && host.config.open.is_some_and(|(_, seat)| seat == player)
            && token.matches_world(world)
    }

    /// Makes a state (`EECPLuaState::EECPLuaState`): check [`Self::is_open`].
    pub(crate) fn new(config: Config, owner: Option<&BindingOwner>) -> LuaHost {
        let mut host = Self::allocate(config);
        if !host.is_open() {
            return host;
        }
        host.ctx().at_panic(Function::new::<HostCb<CB_PANIC>>());
        if !host.call(owner, Job::new(JobKind::Setup), None, b"setup") {
            let e = std::mem::take(&mut host.error);
            host.close();
            host.fail(Status::NoState, e);
        }
        if host.is_open() && host.alloc.world.is_some() {
            host.ctx().set_gc_pause(GC_PAUSE);
        }
        host
    }

    /// Create a state before installing any libraries. The unit bindings'
    /// golden driver installs a smaller set and measures every allocation.
    fn allocate(mut config: Config) -> LuaHost {
        let world = config.world.take();
        let rng = config.seed;
        let limit = config.memory_limit;
        let host = RefCell::new(Host {
            #[cfg(test)]
            replay_output: String::new(),
            config,
            rng,
            used: 0,
            over_budget: false,
            personality: LUA_NOREF,
            memory: LUA_NOREF,
            module: Vec::new(),
            status: Status::Ok,
            no_file: false,
            syntax: false,
            job_found: false,
            #[cfg(not(test))]
            player_teams: None,
            #[cfg(not(test))]
            installed_time: None,
        });
        let alloc = Vm::new(AllocState { world, host }, limit, HASH_SEED);
        let mut host = LuaHost { alloc, error: Vec::new() };
        if !host.is_open() {
            host.fail(Status::NoState, b"lua_newstate failed (memory limit too small?)".to_vec());
        }
        host
    }

    fn close(&mut self) {
        self.alloc.close()
    }

    /// Shared access to the inner `Host` while no Lua call is active.
    #[inline(always)]
    fn host(&self) -> Ref<'_, Host> {
        self.alloc.host.borrow()
    }

    /// Exclusive access to the inner `Host` while no Lua call is active (never held across a Lua API call).
    #[inline(always)]
    fn host_mut(&mut self) -> RefMut<'_, Host> {
        self.alloc.host.borrow_mut()
    }

    fn fail(&mut self, status: Status, error: Vec<u8>) -> bool {
        self.alloc.host.borrow_mut().status = status;
        self.error = error;
        false
    }

    fn no_state(&mut self) -> bool {
        self.fail(Status::NoState, b"no Lua state".to_vec())
    }

    fn binding(&self, owner: Option<&BindingOwner>) -> Option<VmBinding> {
        let publication = self.alloc.world.clone()?;
        let owner = owner.expect("a gameplay script is called for its World");
        let token = match owner {
            BindingOwner::Game(cell) => publication.read_for(*cell),
            BindingOwner::Standalone(store) => publication.read_for_vm(store),
        };
        Some((token, owner.clone()))
    }

    /// Runs a job in lua_pcall with the budget; with `result`, converts the job's result into it.
    fn call(&mut self, owner: Option<&BindingOwner>, mut job: Job, result: Option<&mut Value>, what: &[u8]) -> bool {
        // A callback may release the driver's last store reference. Pin the
        // original arena above lua_pcall, never on a binding stack that a Lua
        // error can skip.
        let _session = match owner {
            Some(BindingOwner::Standalone(store)) => {
                let Some(store) = store.upgrade() else {
                    return self.fail(Status::NoState, b"closed Lua session".to_vec());
                };
                Some(store)
            }
            _ => None,
        };
        self.error.clear();
        {
            let mut h = self.host_mut();
            h.status = Status::Ok;
            h.job_found = false;
            h.used = 0;
            h.over_budget = false;
            h.no_file = false;
            h.syntax = false;
        }
        self.alloc.start_job();
        job.binding = self.binding(owner);
        let ctx = self.ctx();
        let base = ctx.get_top();
        ctx.push_cfunction(Function::new::<HostCb<CB_MESSAGE>>());
        ctx.push_cfunction(Function::new::<HostCb<CB_RUN_JOB>>());
        ctx.set_hook(Some(Hook::new::<BudgetHook>()), LUA_MASKCOUNT, HOOK_STEP as i32);
        let status = self.alloc.pcall_with(&job, 0, 1, base + 1);
        ctx.set_hook(None, 0, 0);
        let mut failure = None;
        if status != LUA_OK {
            let msg = ctx.to_cstr(-1).map_or(&b"error"[..], CStr::to_bytes);
            let message = joined(what, msg);
            // a memory error re-raised by require arrives as a runtime error with Lua's memory message
            let alloc_failed = self.alloc.memory().failed();
            let s = {
                let h = self.host();
                let memory = status == LUA_ERRMEM || (alloc_failed && contains(&message, b"not enough memory"));
                if h.over_budget {
                    Status::Budget
                } else if memory {
                    Status::Memory
                } else if h.syntax {
                    Status::Syntax
                } else if h.no_file {
                    Status::NoFile
                } else {
                    Status::Runtime
                }
            };
            failure = Some((s, message));
        } else if let Some(out) = result {
            let mut c = Converter::new(ctx, b"result");
            match c.convert(-1) {
                Some(v) => *out = v,
                None => failure = Some((Status::BadValue, joined(what, &c.error))),
            }
        }
        ctx.set_top(base);
        match failure {
            Some((status, message)) => self.fail(status, message),
            None => true,
        }
    }

    pub fn is_open(&self) -> bool {
        self.alloc.is_open()
    }
    pub fn status(&self) -> Status {
        self.host().status
    }
    pub fn error(&self) -> &[u8] {
        &self.error
    }
    pub fn used(&self) -> i64 {
        self.host().used
    }
    pub fn memory_used(&self) -> usize {
        self.alloc.memory().used()
    }
    pub fn memory_peak(&self) -> usize {
        self.alloc.memory().peak()
    }
    pub fn rng_state(&self) -> u64 {
        self.host().rng
    }
    pub fn random(&mut self) -> u64 {
        lua_value::splitmix(&mut self.host_mut().rng)
    }

    /// `LoadPersonality` (`reload` false) / `Reload` (true): require(module), which must return a table with a step
    /// function.
    pub(crate) fn load(&mut self, owner: Option<&BindingOwner>, module: Option<&CStr>, reload: bool) -> bool {
        if !self.is_open() {
            return self.no_state();
        }
        let text = {
            let mut h = self.host_mut();
            if reload {
                if h.module.is_empty() {
                    drop(h);
                    return self.fail(Status::NotLoaded, b"no personality loaded".to_vec());
                }
            } else {
                h.module = module.expect("module name required").to_bytes_with_nul().to_vec();
            }
            h.module.clone()
        };
        let mut j = Job::new(JobKind::Require);
        j.text = CStr::from_bytes_with_nul(&text).unwrap_or(c"").to_owned();
        j.reset = reload;
        self.call(owner, j, None, &text[..text.len() - 1])
    }

    /// `Init`/`Step`/`CallOptional`: personality[name](view, memory) with `budget` (0: the config's) -> its result
    /// converted into `out` (nil when there is no such function: `found` false, an error unless `optional`).
    #[expect(clippy::too_many_arguments, reason = "the entry's inputs and its two results")]
    pub(crate) fn entry(
        &mut self,
        owner: Option<&BindingOwner>,
        name: &CStr,
        optional: bool,
        view: &Input,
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
            let mut h = self.host_mut();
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
        j.text = name.to_owned();
        j.optional = optional;
        j.value = Some(view.clone());
        what.push(b'.');
        what.extend_from_slice(name.to_bytes());
        let ok = self.call(owner, j, Some(out), &what);
        self.host_mut().config.budget = saved;
        if !ok {
            return false;
        }
        *found = self.host().job_found;
        if !*found {
            *out = Value::Nil;
        }
        // `micro` runs several times between two steps, and its orders are already given: what it leaves in the
        // memory is for the next step's check, or a save's.
        !check_mem || name == c"micro" || self.check_memory()
    }

    /// `Run`: a chunk of source text (mode "t") with the budget -> its first result.
    #[cfg(test)]
    pub(crate) fn run(&mut self, owner: Option<&BindingOwner>, source: &[u8], name: &CStr, out: &mut Value) -> bool {
        *out = Value::Nil;
        if !self.is_open() {
            return self.no_state();
        }
        let mut chunk = b"=".to_vec();
        chunk.extend_from_slice(name.to_bytes_with_nul());
        let mut j = Job::new(JobKind::Run);
        j.source = source.to_vec();
        j.chunk = CStr::from_bytes_with_nul(&chunk).unwrap_or(c"").to_owned();
        self.call(owner, j, Some(out), name.to_bytes())
    }

    #[inline(always)]
    fn ctx(&self) -> LuaCtx<'_> {
        LuaCtx::new(self.alloc.context())
    }

    /// `GetMemory`: the memory table converted.
    pub fn get_memory(&mut self) -> Option<Value> {
        if !self.is_open() {
            self.no_state();
            return None;
        }
        self.error.clear();
        self.alloc.start_job();
        let memory = {
            let mut h = self.host_mut();
            h.status = Status::Ok;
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

    /// Whether the memory is plain data, which a save can hold: `get_memory`'s answer and status without building the
    /// value. Only a memory that is not plain data is converted, for the message with its path.
    pub(super) fn check_memory(&mut self) -> bool {
        if self.is_open() {
            let memory = self.host().memory;
            let ctx = self.ctx();
            let base = ctx.get_top();
            ctx.raw_geti(LUA_REGISTRYINDEX, memory as i64);
            let ok = ctx.is_plain_data(-1, MAX_DEPTH);
            ctx.set_top(base);
            if ok {
                self.error.clear();
                self.host_mut().status = Status::Ok;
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

    /// `RestoreMemory`: the memory and the RNG state back from [`Self::save_memory`]'s bytes (a loaded game: after the
    /// personality's load, instead of its init).
    pub(crate) fn restore_memory(&mut self, owner: Option<&BindingOwner>, b: &[u8]) -> bool {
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
        j.value = Some(Input::Value(Rc::new(memory)));
        if !self.call(owner, j, None, b"restore memory") {
            return false;
        }
        self.host_mut().rng = rng;
        true
    }
}

/// Run the unit helper golden with its own output and the same allocator,
/// seed and close semantics as a script. No libraries are loaded implicitly.
#[cfg(test)]
pub(super) fn replay(run: impl FnOnce(LuaCtx<'_>, &LuaHost)) -> String {
    let mut host = LuaHost::allocate(Config {
        session: Default::default(),
        world: None,
        seed: 0,
        memory_limit: usize::MAX,
        budget: 0,
        read: None,
        write: None,
        check_memory: false,
        open: None,
    });
    assert!(host.is_open());
    run(host.ctx(), &host);
    host.close();
    assert_eq!(host.memory_used(), 0);
    let mut state = host.host_mut();
    std::mem::take(&mut state.replay_output)
}

#[cfg(test)]
pub(super) fn replay_output(ctx: LuaCtx<'_>, text: &str) {
    with_host(ctx, |host| host.replay_output.push_str(text));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::golden_lua::{gen_value, set, text, Gen, GOLDEN};
    use std::path::PathBuf;

    #[derive(Default)]
    struct Printed(Arc<Mutex<Vec<Vec<u8>>>>);

    impl Printed {
        fn writer(&self) -> WriteFn {
            let lines = Arc::clone(&self.0);
            Arc::new(move |_, text| lines.lock().unwrap().push(text.to_bytes().to_vec()))
        }

        fn take(&self) -> Vec<Vec<u8>> {
            std::mem::take(&mut *self.0.lock().unwrap())
        }
    }

    fn lua_cost(ctx: LuaCtx<'_>) -> i32 {
        ctx.charge(ctx.check_integer(1));
        ctx.push_integer(7);
        1
    }

    // ai.used as the bindings register it (EECPNextUnits.cpp LuaUsed)
    const TEST_CBS: &[fn(LuaCtx<'_>) -> i32] = &[lua_cost, used_binding, seed_binding];

    fn seed_binding(l: LuaCtx<'_>) -> i32 {
        with_bindings(l, |l, _| {
            let seed = l.check_integer(1);
            {
                let command = l.token().script_command(l.owner()).expect("standalone seed binding");
                let owner: &dyn crate::world::game_hooks::GameWorld = &command;
                owner.update(|world| world.set_ai_seed(seed as u32));
            }
            l.charge(l.check_integer(2));
            0
        })
    }

    struct TestCb<const K: usize>;
    impl<const K: usize> Callback for TestCb<K> {
        fn invoke(l: Context<'_>) -> i32 {
            TEST_CBS[K](LuaCtx::new(l))
        }
    }

    fn open_test(l: LuaCtx<'_>, _: crate::ai::CpHandle) {
        l.push_cfunction(Function::new::<TestCb<0>>());
        l.set_field(-2, c"cost");
        l.push_cfunction(Function::new::<TestCb<1>>());
        l.set_field(-2, c"used");
    }

    fn opened(open: OpenFn) -> Option<(OpenFn, crate::ai::CpHandle)> {
        Some((open, crate::ai::CpHandle(crate::ids::PlayerHandle::fixture(1))))
    }

    fn config(seed: u64) -> Config {
        Config {
            session: Default::default(),
            world: None,
            seed,
            budget: 100_000,
            memory_limit: 2_000_000,
            read: None,
            write: None,
            check_memory: false,
            open: opened(open_test),
        }
    }

    #[test]
    fn binding_debit_admits_the_limit_but_never_an_already_revoked_call() {
        let script = LuaHost::new(config(7), None);
        let l = script.ctx();
        with_host(l, |h| {
            h.used = h.config.budget - 4;
            h.over_budget = false;
        });
        assert!(debit(l, 4));
        assert!(debit(l, -1));
        assert!(!debit(l, 1));
        with_host(l, |h| {
            assert_eq!(h.used, h.config.budget + 1);
            h.used = 0;
            h.over_budget = true;
        });
        assert!(!debit(l, 0));
    }

    /// What a script of any origin cannot do, and that each ends with the same count of instructions every time.
    #[test]
    fn a_script_reaches_nothing_outside_and_cannot_run_on() {
        let run = |text: &str| {
            let mut script = LuaHost::new(config(7), None);
            let mut out = Value::Nil;
            let ran = script.run(None, text.as_bytes(), c"t", &mut out);
            (ran, script.status(), script.used(), out)
        };
        let names = "io os package debug coroutine load loadfile dofile loadstring collectgarbage warn";
        let shut = format!(
            r#"for name in ("{names}"):gmatch("%a+") do assert(_G[name] == nil, name) end
            assert(string.dump == nil and not pcall(require, "../secret") and not pcall(require, "/etc/hosts"))
            assert(not pcall(require, "socket.core") and getmetatable("").__index == string)
            return true"#
        );
        assert_eq!(run(&shut).3, Value::Bool(true), "{:?}", run(&shut).1);
        for endless in [
            "while true do end",
            "while true do pcall(function() while true do end end) end",
            "local function f() return f() end f()",
            r#"while true do pcall(string.find, ("a"):rep(300), ("a*"):rep(30) .. "b") end"#,
            r#"while true do pcall(string.find, ("a"):rep(300), ("a*"):rep(30) .. "()%1") end"#,
            r#"while true do pcall(string.find, ("a"):rep(300), ("x*"):rep(300) .. ("a*"):rep(30) .. "b") end"#,
            r#"while true do pcall(table.move, {}, 1, 1 << 60, 2) end"#,
        ] {
            let (ran, status, used, _) = run(endless);
            assert!(!ran && status == Status::Budget, "{endless}: {status:?}");
            assert_eq!(run(endless).2, used, "{endless}");
        }
        for greedy in [
            r#"local t = {} while true do t[#t + 1] = ("x"):rep(1000) .. #t end"#,
            r#"local s = "x" while true do s = s .. s end"#,
            r#"local s = ("x"):rep(1 << 19) while true do tostring(s) end"#,
        ] {
            let (ran, status, used, _) = run(greedy);
            assert!(!ran && status == Status::Memory, "{greedy}: {status:?}");
            assert_eq!(run(greedy).2, used, "{greedy}");
        }
    }

    #[test]
    fn world_binding_is_local_to_its_interpreter_and_releases_the_config_borrow() {
        struct TestOwner;
        impl crate::world::game_hooks::GameWorld for TestOwner {
            fn read(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&crate::World)) {
                f(&crate::World::new());
            }
            fn write(&self, _: &'static std::panic::Location<'static>, _: &mut dyn FnMut(&mut crate::World)) {
                unreachable!()
            }
        }
        let mut gameplay = config(10);
        gameplay.world = Some(crate::world::view::WorldPublication::none());
        let owner = Some(&BindingOwner::Game(&TestOwner));
        let script = LuaHost::new(gameplay, owner);
        let replay = LuaHost::new(config(11), None);
        assert_eq!(script.ctx().set_gc_pause(GC_PAUSE), GC_PAUSE);
        assert_ne!(replay.ctx().set_gc_pause(GC_PAUSE), GC_PAUSE);
        {
            let binding = script.binding(owner).unwrap();
            let l = script.ctx().bind(&binding);
            let token = l.token();
            with_alloc(replay.ctx(), |other| assert!(other.world.is_none()));
            assert!(std::ptr::eq(token, l.token()));
            let mut visited = false;
            with_host(script.ctx(), |host| {
                assert_eq!(host.config.seed, 10);
                l.owner().inspect(|_| visited = true);
            });
            assert!(visited);
            assert!(token.header().is_none());
        }
    }

    #[test]
    fn standalone_vm_releases_its_original_store_after_a_budget_error() {
        use crate::world::game_hooks::WorldStore;

        let store = Rc::new(WorldStore::default());
        let weak = Rc::downgrade(&store);
        let mut gameplay = config(12);
        gameplay.open = opened(|l, _| {
            l.push_cfunction(Function::new::<TestCb<2>>());
            l.set_field(-2, c"seed");
        });
        gameplay.world = Some(crate::world::view::WorldPublication::none());
        let owner = BindingOwner::Standalone(weak.clone());
        let mut script = LuaHost::new(gameplay, Some(&owner));
        // The error jumps out of a live binding, after the edit has committed.
        assert!(!script.run(Some(&owner), b"ai.seed(17, 500000)", c"fail", &mut Value::Nil));
        assert_eq!(script.status(), Status::Budget);
        {
            let (token, _) = script.binding(Some(&owner)).unwrap();
            assert_eq!(token.inspect(|world| Some(world.ai_game_seed)), Some(17));
        }
        assert_eq!(Rc::strong_count(&store), 1);
        drop(store);
        let replacement = Rc::new(WorldStore::default());
        replacement.update(|world| world.set_ai_seed(43));
        assert!(weak.upgrade().is_none());
        {
            let (token, _) = script.binding(Some(&owner)).unwrap();
            assert_eq!(token.inspect(|world| Some(world.ai_game_seed)), None);
        }
    }

    #[test]
    fn standalone_call_pins_its_store_until_return_but_never_between_jobs() {
        use crate::world::game_hooks::WorldStore;
        use std::sync::Arc;

        let store = Rc::new(WorldStore::default());
        let weak = Rc::downgrade(&store);
        let mut gameplay = config(12);
        gameplay.session = store.inspect(|world| world.ai_session().clone());
        gameplay.world = Some(crate::world::view::WorldPublication::none());
        let owner = BindingOwner::Standalone(weak.clone());
        thread_local! {
            static DRIVER: RefCell<Option<Rc<WorldStore>>> = const { RefCell::new(None) };
        }
        DRIVER.set(Some(store));
        let alive = Arc::new(Mutex::new(false));
        let during_print = alive.clone();
        gameplay.write = Some(Arc::new(move |owner, _| {
            drop(DRIVER.take());
            let Some(BindingOwner::Standalone(original)) = owner else { panic!("missing owner") };
            *during_print.lock().unwrap() = original.upgrade().is_some();
        }));
        let mut script = LuaHost::new(gameplay, Some(&owner));
        assert_eq!(weak.strong_count(), 1);
        assert!(script.run(Some(&owner), b"print('release')", c"run", &mut Value::Nil));
        assert!(*alive.lock().unwrap());
        assert!(weak.upgrade().is_none());
        let rng = script.rng_state();
        assert!(!script.run(Some(&owner), b"return ai.random(10)", c"closed", &mut Value::Nil));
        assert_eq!(script.status(), Status::NoState);
        assert_eq!(script.error(), b"closed Lua session");
        assert_eq!(script.rng_state(), rng);
    }

    /// Each step runs the next of `chunks` on the memory, as a personality's step would.
    fn remembering(chunks: &[&str]) -> LuaHost {
        let mut source = String::from("local steps = {\n");
        for chunk in chunks {
            source += &format!("function(memory) {chunk} end,\n");
        }
        source += "}\nlocal n = 0\n\
                   return {step = function(view, memory) n = n + 1 steps[n](memory) return {{verb = 'x'}} end}";
        let mut settings = config(9);
        settings.check_memory = true;
        settings.read = Some(Box::new(move |_: &str| Some(source.clone().into_bytes())));
        let mut host = LuaHost::new(settings, None);
        assert!(host.load(None, Some(c"remembering"), false), "{}", String::from_utf8_lossy(host.error()));
        host
    }

    fn step(host: &mut LuaHost) -> bool {
        let mut orders = Value::Nil;
        host.entry(None, c"step", false, &Input::Value(Rc::new(Value::Nil)), 0, &mut orders, &mut false)
    }

    /// A script may walk the view with pairs: it must come out as the tree pushed value by value would.
    #[test]
    fn a_view_written_into_the_script_iterates_like_its_tree() {
        use crate::ai::names::StrategyEventKind;
        use crate::ai::next_save::StrategyEvent;
        use crate::ai::next_value::*;
        use crate::ids::ClassId;
        let row = |n: i32| [n, n + 1, n + 2, n + 3, n + 4];
        let mut view =
            View { player: 2, stock: row(10), income: row(20), wood_x: 3, wood_drop: 1, ..Default::default() };
        for n in 0..9 {
            view.sites.push(Site {
                index: n,
                id: 40 + n,
                resource: n - 1, // none, the five, and two past them
                blocked: n - 1,
                ready: row(n),
                holds: row(-n),
                ..Default::default()
            });
            view.buildings.push(Buildings { unit_type: ClassId::new(n as u16), queue: n, ..Default::default() });
            view.costs.push(ClassCost {
                unit_type: ClassId::new(n as u16),
                producer: ClassId::from_record(n % 3 - 1),
                cost: row(n),
                ..Default::default()
            });
            view.enemies.push(Enemy { player: n, ..Default::default() });
            view.threats.push(Threat { player: n, ..Default::default() });
            view.soldiers.push(Soldiers { unit_type: ClassId::new(5), count: n, strength: 1 });
            view.events.push(StrategyEvent { kind: StrategyEventKind::from_number(n), unit_type: n, count: 2 });
        }
        view.site_units = (0..7).map(|n| (0..n).collect()).collect();
        let results = vec![crate::ai::next_save::OrderResult { verb: b"a\0b".to_vec(), code: 2, reason: 6, count: 1 }];
        let step = Rc::new(StepView { view, results, session: Default::default() });
        let walk = |input: Input| {
            let mut settings = config(3);
            settings.budget = 10_000_000;
            settings.read = Some(Box::new(|_: &str| {
                let text = "local function walk(t, out)
                    for k, v in pairs(t) do
                        out[#out + 1] = tostring(k) .. '=' .. (type(v) == 'table' and #v .. '{' or tostring(v))
                        if type(v) == 'table' then walk(v, out) out[#out + 1] = '}' end
                    end
                    return out
                end
                return {step = function(view) return walk(view, {}) end}";
                Some(text.into())
            }));
            let mut host = LuaHost::new(settings, None);
            assert!(host.load(None, Some(c"walk"), false));
            let mut order = Value::Nil;
            assert!(host.entry(None, c"step", false, &input, 0, &mut order, &mut false), "{}", c_text(host.error()));
            order
        };
        let written = walk(Input::View(step.clone()));
        assert!(matches!(&written, Value::Array(lines) if lines.len() > 1000));
        assert_eq!(written, walk(Input::Value(Rc::new(step.to_value()))));
    }

    #[test]
    fn a_step_that_leaves_more_than_data_in_the_memory_fails_with_its_path() {
        let only = "(only integers, strings, booleans and tables)";
        let deep = |n: usize| format!("local t = memory for i = 1, {n} do t.a = {{}} t = t.a end");
        for (chunk, error) in [
            ("memory.plan = {next = print}", format!("memory.plan.next: a function {only}")),
            ("memory.plan = {1, {x = 0.5}}", format!("memory.plan[2].x: a float {only}")),
            ("memory.plan = 4 / 2", format!("memory.plan: a float {only}")),
            ("memory.plan = {} memory.plan.back = memory", "memory.plan.back: a cycle".to_string()),
            ("memory.plan = setmetatable({}, {})", "memory.plan: a table with a metatable".to_string()),
            ("setmetatable(memory, {__index = {}})", "memory: a table with a metatable".to_string()),
            ("memory[1.5] = 1", "memory: a float key".to_string()),
            ("memory[true] = 1", "memory: a key that is not an integer or a string".to_string()),
            (&deep(MAX_DEPTH), format!("memory{}: nested too deep", ".a".repeat(MAX_DEPTH))),
        ] {
            let mut host = remembering(&["memory.kept = 1", chunk, "", "memory.plan = nil"]);
            let mut saved = Vec::new();
            assert!(step(&mut host) && host.save_memory(&mut saved), "{chunk}");
            // the step that stores it fails, each later one until it is gone, and no save holds it
            for later in 0..2 {
                assert!(!step(&mut host), "{chunk}, {later}");
                assert_eq!((host.status(), c_text(host.error())), (Status::BadValue, error.clone()), "{chunk}");
                assert!(!host.save_memory(&mut saved) && saved.is_empty(), "{chunk}");
                assert_eq!((host.status(), c_text(host.error())), (Status::BadValue, error.clone()), "{chunk}");
            }
            if error.starts_with("memory.plan") {
                assert!(step(&mut host) && host.error().is_empty(), "{chunk}");
                assert_eq!(host.status(), Status::Ok);
                assert_eq!(text(&host.get_memory().unwrap()), "{kept=1}");
            }
        }
    }

    /// In a game a bad memory lies there until the next look, up to `MEMORY_CHECK_STEPS` steps later.
    #[test]
    fn unchecked_bad_memory_harms_no_step_before_the_next_check() {
        for (chunk, error) in [
            (
                "memory.plan = {next = print}",
                "memory.plan.next: a function (only integers, strings, booleans and tables)",
            ),
            // a cycle with many ways round it: only a walk that ends at the first repeat comes back
            ("for i = 1, 40 do memory[i] = memory end memory.plan = {memory, memory}", ": a cycle"),
        ] {
            let source = format!(
                "local n = 0
                local function use(memory)
                    for _, v in each(memory) do assert(v ~= nil) end
                    assert(memory.kept == 1 and #ai.keys(memory) > 1)
                end
                return {{
                    init = function(view, memory) memory.kept = 1 end,
                    step = function(view, memory)
                        n = n + 1
                        if n == 1 then {chunk} end
                        use(memory)
                        -- garbage enough to have the collector walk the memory
                        local t = {{}} for i = 1, 5000 do t[i] = {{i}} end
                        return {{{{verb = 'x', n = n}}}}
                    end,
                    micro = function(view, memory) use(memory) end,
                }}"
            );
            let mut settings = config(9);
            settings.read = Some(Box::new(move |_: &str| Some(source.clone().into_bytes())));
            let mut host = LuaHost::new(settings, None);
            assert!(host.load(None, Some(c"game"), false), "{}", c_text(host.error()));
            let reports =
                |host: &LuaHost| host.status() == Status::BadValue && host.error().ends_with(error.as_bytes());
            let view = Input::Value(Rc::new(Value::Nil));
            let (mut out, mut found) = (Value::Nil, false);
            assert!(host.entry(None, c"init", true, &view, 0, &mut out, &mut found) && host.check_memory());
            for n in 1..=crate::ai::next_state::MEMORY_CHECK_STEPS {
                assert!(host.entry(None, c"step", false, &view, 0, &mut out, &mut found), "{}", c_text(host.error()));
                assert_eq!(text(&out), format!("[{{n={n},verb=\"x\"}}]"), "{chunk}");
                assert!(host.entry(None, c"micro", true, &view, 0, &mut out, &mut found) && found, "{chunk}");
                // a save in between reports it and leaves the script as it was
                let mut saved = Vec::new();
                assert!(!host.save_memory(&mut saved) && saved.is_empty(), "{chunk}");
                assert!(reports(&host), "{chunk}: {}", c_text(host.error()));
            }
            assert!(!host.check_memory() && reports(&host), "{chunk}: {}", c_text(host.error()));
        }
    }

    #[test]
    fn bad_memory_left_by_a_micro_call_fails_the_next_step_or_save() {
        let source = b"local n = 0\n\
            return {step = function() end, micro = function(view, memory)\n\
            n = n + 1 if n == 2 then memory.plan = nil else memory.plan = print end end}";
        let mut settings = config(9);
        settings.check_memory = true;
        settings.read = Some(Box::new(move |_: &str| Some(source.to_vec())));
        let mut host = LuaHost::new(settings, None);
        assert!(host.load(None, Some(c"micro"), false), "{}", c_text(host.error()));
        let micro = |host: &mut LuaHost| {
            let (mut result, mut found) = (Value::Nil, false);
            host.entry(None, c"micro", true, &Input::Value(Rc::new(Value::Nil)), 0, &mut result, &mut found) && found
        };
        let bad = "memory.plan: a function (only integers, strings, booleans and tables)";
        let mut saved = Vec::new();

        assert!(micro(&mut host) && host.error().is_empty());
        assert_eq!(host.status(), Status::Ok);
        assert!(!host.save_memory(&mut saved) && saved.is_empty());
        assert_eq!((host.status(), c_text(host.error())), (Status::BadValue, bad.to_string()));
        assert!(!step(&mut host));
        assert_eq!((host.status(), c_text(host.error())), (Status::BadValue, bad.to_string()));

        // the next call takes it out again: nothing is left to report
        assert!(micro(&mut host) && host.error().is_empty());
        assert!(step(&mut host) && host.save_memory(&mut saved));
        assert!(micro(&mut host) && !step(&mut host));
    }

    #[test]
    fn the_check_accepts_what_a_save_holds() {
        let deepest = format!("local t = memory for i = 1, {} do t.a = {{}} t = t.a end", MAX_DEPTH - 1);
        for chunk in [
            "",
            "memory.a = {1, 2, {}, {b = {}}} memory[-3] = 's' memory.c = false memory[7] = math.mininteger",
            // the same table twice, but not inside itself
            "local t = {x = {1}} memory.a = {t, t} memory.b = t.x",
            deepest.as_str(),
        ] {
            let mut host = remembering(&[chunk, ""]);
            assert!(step(&mut host), "{chunk}: {}", c_text(host.error()));
            let memory = host.get_memory().expect(chunk);
            let mut saved = Vec::new();
            assert!(host.save_memory(&mut saved));
            let mut loaded = remembering(&["", ""]);
            assert!(loaded.restore_memory(None, &saved) && step(&mut loaded), "{chunk}");
            assert!(lua_value::equal(&memory, &loaded.get_memory().unwrap()), "{chunk}");
        }
    }

    #[test]
    fn map_seed_selects_the_player_stream_and_saved_memory_resumes_it() {
        use crate::ai::next_state::{NextState, ScriptPlan};
        fn script(world: &crate::World, player: u32) -> LuaHost {
            let mut state = NextState { script: b"seeded".to_vec(), ..Default::default() };
            let ScriptPlan::Open { seed, .. } = state.plan_script(
                world.ai_session(),
                crate::ids::PlayerId::from_index(player as usize).unwrap(),
                world.ai_game_seed,
                &[],
            ) else {
                panic!("fresh script")
            };
            let mut settings = config(seed);
            settings.session = world.ai_session().clone();
            LuaHost::new(settings, None)
        }

        let mut first = crate::World::new();
        let mut other = crate::World::new();
        first.set_ai_seed(0xf123_4567);
        other.set_ai_seed(42);
        first.restore_gameplay_seed(99);
        let mut lua = script(&first, 2);
        assert_eq!(lua.rng_state(), 0xf123_4567_0000_0002);
        assert_eq!(script(&first, 3).rng_state(), 0xf123_4567_0000_0003);
        assert_eq!(script(&other, 2).rng_state(), 0x0000_002a_0000_0002);
        let initial = lua.random();
        let mut memory = Vec::new();
        assert!(lua.save_memory(&mut memory));
        let expected = lua.random();
        assert_eq!(first.gameplay_seed(), 99);

        first.clear();
        assert_eq!(script(&first, 2).rng_state(), 2);
        first.set_ai_seed(0xf123_4567);
        let mut restored = script(&first, 2);
        assert_eq!(restored.random(), initial);
        restored.random();
        assert!(restored.restore_memory(None, &memory));
        assert_eq!(restored.random(), expected);
    }

    #[test]
    fn state_and_callbacks_share_only_the_configured_session() {
        let first = config(10);
        first.session.configure(crate::ai::Inputs { test_spawn: true, ..Default::default() });
        let host = LuaHost::new(first, None);
        let other = LuaHost::new(config(11), None);
        let owner = host.session();
        assert!(std::sync::Arc::ptr_eq(&owner, &session(host.ctx())));
        assert!(!std::sync::Arc::ptr_eq(&owner, &session(other.ctx())));
        assert!(!other.session().inputs().test_spawn);
        assert!(session(host.ctx()).inputs().test_spawn);
    }

    #[test]
    fn script_output_stays_with_its_writer_during_nested_execution() {
        let inner = Printed::default();
        let mut settings = config(15);
        settings.write = Some(inner.writer());
        let nested = Mutex::new(LuaHost::new(settings, None));

        let outer = Printed::default();
        let writer = outer.writer();
        let mut settings = config(11);
        settings.write = Some(Arc::new(move |owner, text| {
            if nested.lock().unwrap().run(None, b"print('inside')", c"inner", &mut Value::Nil) {
                writer(owner, text);
            }
        }));
        let mut host = LuaHost::new(settings, None);
        assert!(host.run(None, b"print('first'); print('second')", c"outer", &mut Value::Nil));
        assert_eq!(outer.take(), [b"first".to_vec(), b"second".to_vec()]);
        assert_eq!(inner.take(), [b"inside".to_vec(), b"inside".to_vec()]);
        drop(host);
        assert_eq!(Arc::strong_count(&outer.0), 1);
        assert_eq!(Arc::strong_count(&inner.0), 1);
    }

    #[test]
    fn a_reader_can_run_and_close_a_different_state() {
        let mut nested = Some(LuaHost::new(config(15), None));
        let closed = Arc::clone(nested.as_ref().unwrap().alloc.memory());
        let mut settings = config(11);
        settings.read = Some(Box::new(move |_| {
            let mut host = nested.take()?;
            let mut value = Value::Nil;
            if host.run(None, b"ai.cost(123); return ai.random(2, 2)", c"nested", &mut value)
                && value == Value::Int(2)
                && host.used() == 123
            {
                Some(b"ai.cost(61); return ai.random(3, 3)".to_vec())
            } else {
                None
            }
        }));
        let mut host = LuaHost::new(settings, None);
        let mut value = Value::Nil;
        assert!(host.run(None, b"return require('inner')", c"outer", &mut value));
        assert_eq!(value, Value::Int(3));
        assert_eq!(host.used(), 61);
        assert_eq!(closed.used(), 0);
        assert!(host.memory_used() > 0);
        let mut expected = 11;
        lua_value::splitmix(&mut expected);
        assert_eq!(host.rng_state(), expected);
    }

    #[test]
    fn failed_setup_releases_the_state_once() {
        let mut settings = config(5);
        settings.open = opened(|ctx, _| {
            ctx.error_msg(c"setup failed");
        });
        let host = LuaHost::new(settings, None);
        assert!(!host.is_open());
        assert_eq!(host.status(), Status::NoState);
        assert!(contains(host.error(), b"setup failed"));
        assert!(host.memory_peak() > 0);
        assert_eq!(host.memory_used(), 0);
        let alloc = Arc::downgrade(host.alloc.memory());
        drop(host);
        assert!(alloc.upgrade().is_none());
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

    fn report(printed: &Printed, out: &mut Vec<String>, hr: &LuaHost, what: &str, ok: bool, result: Option<&Value>) {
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
        for t in printed.take() {
            out.extend(format!("  print: {}", c_text(&t)).split('\n').map(str::to_string));
        }
    }

    fn hex(b: &[u8]) -> String {
        b.iter().map(|c| format!("{c:02x}")).collect()
    }

    /// golden_lua.txt's part B: the driver's commands (chunks.txt) on the Rust state.
    fn part_b(chunks: &str, folder: &std::path::Path) -> Vec<String> {
        let mut out = vec!["== part B".to_string()];
        let printed = Printed::default();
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
                        session: Default::default(),
                        world: None,
                        seed: num(1) as u64,
                        budget: num(2),
                        memory_limit: num(3) as usize,
                        check_memory: num(4) != 0,
                        read: if flags & 2 != 0 { None } else { Some(make_reader(folder.to_path_buf())) },
                        write: if flags & 4 != 0 { None } else { Some(printed.writer()) },
                        open: if flags & 1 != 0 { opened(open_test) } else { None },
                    };
                    let host = LuaHost::new(config, None);
                    out.push(format!("new {} open={}", &l[4..], host.is_open() as i32));
                    report(&printed, &mut out, &host, "new", host.is_open(), None);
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
                    let ok = host.run(None, &src.as_bytes()[..len], &name, &mut r);
                    report(&printed, &mut out, host, &format!("run {}", words[1]), ok, Some(&r));
                }
                "load" => {
                    let host = h.as_mut().unwrap();
                    let m = std::ffi::CString::new(words[1]).unwrap();
                    let ok = host.load(None, Some(&m), false);
                    report(&printed, &mut out, host, l, ok, None);
                }
                "reload" => {
                    let host = h.as_mut().unwrap();
                    let ok = host.load(None, None, true);
                    report(&printed, &mut out, host, l, ok, None);
                }
                "init" | "step" => {
                    let host = h.as_mut().unwrap();
                    let v = Input::Value(Rc::new(view(words[1])));
                    let mut o = Value::Nil;
                    let mut found = false;
                    let name = if words[0] == "init" { c"init" } else { c"step" };
                    let ok = host.entry(None, name, words[0] == "init", &v, 0, &mut o, &mut found);
                    report(&printed, &mut out, host, l, ok, Some(&o));
                }
                "opt" => {
                    let host = h.as_mut().unwrap();
                    let v = Input::Value(Rc::new(view(words[2])));
                    let name = std::ffi::CString::new(words[1]).unwrap();
                    let mut o = Value::Nil;
                    let mut found = true;
                    let ok = host.entry(None, &name, true, &v, num(3), &mut o, &mut found);
                    report(
                        &printed,
                        &mut out,
                        host,
                        &format!("{l}{}", if found { " found" } else { " notfound" }),
                        ok,
                        Some(&o),
                    );
                }
                "save" => {
                    let host = h.as_mut().unwrap();
                    let mut b = Vec::new();
                    let ok = host.save_memory(&mut b);
                    if !ok {
                        b.clear();
                    }
                    report(&printed, &mut out, host, l, ok, None);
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
                    let ok = host.restore_memory(None, &b);
                    report(&printed, &mut out, host, l, ok, None);
                }
                "getmem" => {
                    let host = h.as_mut().unwrap();
                    let m = host.get_memory();
                    let ok = m.is_some();
                    report(&printed, &mut out, host, l, ok, Some(m.as_ref().unwrap_or(&Value::Nil)));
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
        assert_eq!(LUA_MASKCOUNT, 8);
        assert_eq!((LUA_NOREF, LUA_REFNIL), (-2, -1));
        assert_eq!(std::mem::size_of::<lua_Integer>(), 8);
    }
}

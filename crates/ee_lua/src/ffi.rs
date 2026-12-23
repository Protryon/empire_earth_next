//! The part of Lua's C API that `lua_host` calls, declared `extern "C"` (cannot unwind) over `mlua-sys`'s types and
//! constants (`lua55`, `vendored`: Lua 5.5 compiled unmodified from the `lua-src` crate, in the Rust library).
//!
//! Why not `mlua-sys`'s own functions: it declares them `extern "C-unwind"`. Lua raises an error with longjmp, and the
//! MSVC CRT's longjmp unwinds the stack (an SEH unwind). With `panic = "abort"` (the release profile) every Rust
//! function cannot unwind, so rustc puts an abort pad around each call of a function that may unwind: the first
//! script error crossing a Rust frame aborted the game ("panic in a function that cannot unwind"). Declared
//! `extern "C"`, the calls get no pad in either profile; the functions Lua calls are `extern "C-unwind"` (no pad
//! under `panic = "unwind"`, the tests' profile, either). Every macro of `lua.h`/`lauxlib.h` used is spelt here as
//! the C defines it.
#![allow(non_snake_case, non_camel_case_types, clippy::missing_safety_doc)]

use std::ffi::{c_char, c_void};

pub use mlua_sys::{
    luaL_Buffer, lua_Debug, lua_Integer, lua_Number, lua_State, lua_upvalueindex, LUA_ERRMEM, LUA_ERRSYNTAX,
    LUA_GCPARAM, LUA_GCPPAUSE, LUA_GCPSTEPMUL, LUA_MASKCOUNT, LUA_NOREF, LUA_OK, LUA_REFNIL, LUA_REGISTRYINDEX,
    LUA_RIDX_GLOBALS, LUA_TBOOLEAN, LUA_TFUNCTION, LUA_TLIGHTUSERDATA, LUA_TNIL, LUA_TNUMBER, LUA_TSTRING, LUA_TTABLE,
    LUA_TTHREAD, LUA_TUSERDATA,
};

/// Setting a parameter (`LUA_GCPARAM`, all it is called for) raises nothing: `mlua-sys`'s own declaration will do.
pub use mlua_sys::lua_gc;

/// A C function Lua calls (`lua_CFunction`): it may raise (longjmp).
pub type lua_CFunction = unsafe extern "C-unwind" fn(L: *mut lua_State) -> i32;
/// The count hook (`lua_Hook`): it may raise.
pub type lua_Hook = unsafe extern "C-unwind" fn(L: *mut lua_State, ar: *mut lua_Debug);
/// The allocator (`lua_Alloc`): it never raises.
pub type lua_Alloc = unsafe extern "C" fn(ud: *mut c_void, ptr: *mut c_void, osize: usize, nsize: usize) -> *mut c_void;
type lua_KFunction = unsafe extern "C-unwind" fn(L: *mut lua_State, status: i32, ctx: isize) -> i32;

// (Lua's own declarations come from lua.h: lib.rs keeps this module out of the headers)
extern "C" {
    pub fn lua_newstate(f: lua_Alloc, ud: *mut c_void, seed: u32) -> *mut lua_State;
    pub fn lua_close(L: *mut lua_State);
    pub fn lua_atpanic(L: *mut lua_State, panicf: lua_CFunction) -> Option<lua_CFunction>;
    pub fn lua_getallocf(L: *mut lua_State, ud: *mut *mut c_void) -> lua_Alloc;
    pub fn lua_sethook(L: *mut lua_State, func: Option<lua_Hook>, mask: i32, count: i32);

    pub fn lua_absindex(L: *mut lua_State, idx: i32) -> i32;
    pub fn lua_gettop(L: *mut lua_State) -> i32;
    pub fn lua_settop(L: *mut lua_State, idx: i32);
    pub fn lua_pushvalue(L: *mut lua_State, idx: i32);
    pub fn lua_rotate(L: *mut lua_State, idx: i32, n: i32);
    pub fn lua_copy(L: *mut lua_State, fromidx: i32, toidx: i32);
    pub fn lua_checkstack(L: *mut lua_State, n: i32) -> i32;

    pub fn lua_isinteger(L: *mut lua_State, idx: i32) -> i32;
    pub fn lua_type(L: *mut lua_State, idx: i32) -> i32;
    pub fn lua_typename(L: *mut lua_State, tp: i32) -> *const c_char;
    pub fn lua_tonumberx(L: *mut lua_State, idx: i32, isnum: *mut i32) -> lua_Number;
    pub fn lua_tointegerx(L: *mut lua_State, idx: i32, isnum: *mut i32) -> lua_Integer;
    pub fn lua_toboolean(L: *mut lua_State, idx: i32) -> i32;
    pub fn lua_tolstring(L: *mut lua_State, idx: i32, len: *mut usize) -> *const c_char;
    pub fn lua_touserdata(L: *mut lua_State, idx: i32) -> *mut c_void;
    pub fn lua_rawlen(L: *mut lua_State, idx: i32) -> u64;
    pub fn lua_topointer(L: *mut lua_State, idx: i32) -> *const c_void;

    pub fn lua_pushnil(L: *mut lua_State);
    pub fn lua_pushnumber(L: *mut lua_State, n: lua_Number);
    pub fn lua_pushinteger(L: *mut lua_State, n: lua_Integer);
    pub fn lua_pushlstring(L: *mut lua_State, s: *const c_char, len: usize) -> *const c_char;
    pub fn lua_pushcclosure(L: *mut lua_State, f: lua_CFunction, n: i32);
    pub fn lua_pushboolean(L: *mut lua_State, b: i32);

    pub fn lua_getfield(L: *mut lua_State, idx: i32, k: *const c_char) -> i32;
    pub fn lua_rawget(L: *mut lua_State, idx: i32) -> i32;
    pub fn lua_rawgeti(L: *mut lua_State, idx: i32, n: lua_Integer) -> i32;
    pub fn lua_geti(L: *mut lua_State, idx: i32, n: lua_Integer) -> i32;
    pub fn lua_seti(L: *mut lua_State, idx: i32, n: lua_Integer);
    pub fn lua_compare(L: *mut lua_State, idx1: i32, idx2: i32, op: i32) -> i32;
    pub fn lua_createtable(L: *mut lua_State, narr: i32, nrec: i32);
    pub fn lua_newuserdatauv(L: *mut lua_State, sz: usize, nuvalue: i32) -> *mut c_void;
    pub fn lua_getiuservalue(L: *mut lua_State, idx: i32, n: i32) -> i32;
    pub fn lua_getmetatable(L: *mut lua_State, objindex: i32) -> i32;
    pub fn lua_setmetatable(L: *mut lua_State, objindex: i32) -> i32;
    pub fn lua_setfield(L: *mut lua_State, idx: i32, k: *const c_char);
    pub fn lua_rawset(L: *mut lua_State, idx: i32);
    pub fn lua_rawseti(L: *mut lua_State, idx: i32, n: lua_Integer);

    pub fn lua_callk(L: *mut lua_State, nargs: i32, nresults: i32, ctx: isize, k: Option<lua_KFunction>);
    pub fn lua_pcallk(
        L: *mut lua_State,
        nargs: i32,
        nresults: i32,
        errfunc: i32,
        ctx: isize,
        k: Option<lua_KFunction>,
    ) -> i32;
    pub fn lua_error(L: *mut lua_State) -> i32;
    pub fn lua_next(L: *mut lua_State, idx: i32) -> i32;
    pub fn lua_gettable(L: *mut lua_State, idx: i32) -> i32;
    pub fn lua_settable(L: *mut lua_State, idx: i32);

    pub fn luaL_getmetafield(L: *mut lua_State, obj: i32, e: *const c_char) -> i32;
    pub fn luaL_tolstring(L: *mut lua_State, idx: i32, len: *mut usize) -> *const c_char;
    pub fn luaL_argerror(L: *mut lua_State, arg: i32, extramsg: *const c_char) -> i32;
    pub fn luaL_checklstring(L: *mut lua_State, arg: i32, l: *mut usize) -> *const c_char;
    pub fn luaL_checkinteger(L: *mut lua_State, arg: i32) -> lua_Integer;
    pub fn luaL_checkstack(L: *mut lua_State, sz: i32, msg: *const c_char);
    pub fn luaL_checktype(L: *mut lua_State, arg: i32, t: i32);
    pub fn luaL_checkany(L: *mut lua_State, arg: i32);
    pub fn luaL_error(L: *mut lua_State, fmt: *const c_char, ...) -> i32;
    pub fn luaL_len(L: *mut lua_State, idx: i32) -> lua_Integer;
    pub fn luaL_ref(L: *mut lua_State, t: i32) -> i32;
    pub fn luaL_unref(L: *mut lua_State, t: i32, r: i32);
    pub fn luaL_loadbufferx(
        L: *mut lua_State,
        buff: *const c_char,
        sz: usize,
        name: *const c_char,
        mode: *const c_char,
    ) -> i32;
    pub fn luaL_traceback(L: *mut lua_State, L1: *mut lua_State, msg: *const c_char, level: i32);
    pub fn luaL_requiref(L: *mut lua_State, modname: *const c_char, openf: lua_CFunction, glb: i32);
    pub fn luaL_buffinit(L: *mut lua_State, B: *mut luaL_Buffer);
    pub fn luaL_prepbuffsize(B: *mut luaL_Buffer, sz: usize) -> *mut c_char;
    pub fn luaL_addvalue(B: *mut luaL_Buffer);
    pub fn luaL_pushresult(B: *mut luaL_Buffer);
}

extern "C-unwind" {
    // only passed to luaL_requiref, never called from Rust
    pub fn luaopen_base(L: *mut lua_State) -> i32;
    pub fn luaopen_table(L: *mut lua_State) -> i32;
    pub fn luaopen_string(L: *mut lua_State) -> i32;
    pub fn luaopen_math(L: *mut lua_State) -> i32;
    pub fn luaopen_utf8(L: *mut lua_State) -> i32;
}

// ---- lua.h's and lauxlib.h's constants

/// `lua_compare`'s less-than.
pub const LUA_OPLT: i32 = 1;

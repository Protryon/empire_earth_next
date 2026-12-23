//! TEST ONLY: the trace of the AI bindings' calls (`ai.*`, docs/Ai/AI_LUA_UNITS.md), the golden of the per-unit
//! interface's port (docs/progress/ai-lua-host.md).
//!
//! `EE_AI_BINDING_TRACE` set in the environment (`full`: the values' text too; anything else: their FNV-1a 64 only)
//! makes each binding call write two lines through the debug output (the C++'s `ESDebugOut`, so EE-SIM's
//! trace file holds them beside the EE-AI lines, which `sim_oracle.py compare` keeps apart: `EE-AIB` is not
//! `EE-AI `):
//!
//! ```text
//! EE-AIB > units a=<hash> [<text of the arguments>]
//! EE-AIB < units n=1 r=<hash> [<text of the results>]
//! ```
//!
//! and each strategy step one line of its view and its orders (`step v=<hash> o=<hash>`). A binding that raises
//! writes only its first line. The text of a value is read without a metamethod, a conversion or an allocation in
//! the Lua state (raw `lua_next`, numbers by `lua_tointegerx`/`lua_tonumberx`, strings by `lua_tolstring` on strings
//! only), so the trace cannot change what the script sees; a `lua_checkstack` grows the stack only when fewer than
//! 12 slots are free, which no binding leaves. Tables are written to a depth of 4, keys in `lua_next`'s order: the
//! order the binding built them in, which the port must keep.
#![allow(clippy::missing_safety_doc)] // each function's contract is its doc's "Safety:"

use std::ffi::{CStr, CString};
use std::fmt::Write as _;

use crate::ai::lua_api::*;

/// The inputs are immutable for the lifetime of this session.
fn mode(session: &super::Session) -> i32 {
    match session.inputs().binding_trace.as_deref() {
        Some("full") => 2,
        None | Some("" | "0") => 0,
        Some(_) => 1,
    }
}

/// Whether the binding trace is on.
pub(crate) fn ee_ai_binding_trace_on(session: &super::Session) -> bool {
    mode(session) > 0
}

/// FNV-1a 64.
pub fn fnv64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn emit(line: &str) {
    let mut text = Vec::with_capacity(line.len() + 1);
    text.extend_from_slice(line.as_bytes());
    text.push(b'\n');
    if let Ok(c) = CString::new(text) {
        ee_base::error::debug_out(c.to_bytes());
    }
}

fn escape(out: &mut String, bytes: &[u8]) {
    out.push('"');
    for &b in bytes {
        match b {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            0x20..=0x7e => out.push(b as char),
            _ => {
                let _ = write!(out, "\\x{b:02x}");
            }
        }
    }
    out.push('"');
}

/// The text of the value at `index` (absolute), as the module doc says.
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn value_text(l: LuaCtx<'_>, index: i32, depth: u32, out: &mut String) {
    let t = l.type_of(index);
    match t {
        LUA_TNIL => out.push_str("nil"),
        LUA_TBOOLEAN => out.push_str(if l.to_boolean(index) { "true" } else { "false" }),
        LUA_TNUMBER => {
            if l.is_integer(index) {
                let _ = write!(out, "{}", l.to_integer(index));
            } else {
                let _ = write!(out, "{:?}", l.to_number(index));
            }
        }
        LUA_TSTRING => {
            escape(out, l.to_bytes(index).unwrap_or(&[]));
        }
        LUA_TTABLE => {
            if depth >= 4 {
                out.push_str("{...}");
                return;
            }
            if !l.check_stack(12) {
                out.push_str("{?}");
                return;
            }
            out.push('{');
            let mut first = true;
            l.push_nil();
            while l.next(index) {
                if !first {
                    out.push(',');
                }
                first = false;
                let top = l.get_top();
                value_text(l, top - 1, depth + 1, out);
                out.push('=');
                value_text(l, top, depth + 1, out);
                l.pop(1);
            }
            out.push('}');
        }
        _ => {
            out.push_str(&l.type_name(t).to_string_lossy());
        }
    }
}

/// The text of the stack slots `first..=last` (absolute), comma separated.
#[cfg_attr(test, allow(dead_code))]
fn slots_text(l: LuaCtx<'_>, first: i32, last: i32) -> String {
    let mut s = String::new();
    for i in first..=last {
        if i > first {
            s.push(',');
        }
        value_text(l, i, 0, &mut s);
    }
    s
}

#[cfg_attr(test, allow(dead_code))]
fn line(session: &super::Session, head: &str, text: &str) -> String {
    let mut s = format!("{head}{:016x}", fnv64(text.as_bytes()));
    if mode(session) >= 2 {
        s.push(' ');
        s.push_str(text);
    }
    s
}

/// A binding's call begins: its arguments are the stack.
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn trace_enter(session: &super::Session, l: LuaCtx<'_>, name: &CStr) {
    if mode(session) == 0 {
        return;
    }
    let text = slots_text(l, 1, l.get_top());
    let name = name.to_string_lossy();
    emit(&line(session, &format!("EE-AIB > {name} a="), &text));
}

/// A binding returned `results` values (the stack's top ones).
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn trace_leave(session: &super::Session, l: LuaCtx<'_>, name: &CStr, results: i32) {
    if mode(session) == 0 {
        return;
    }
    let top = l.get_top();
    let text = slots_text(l, top - results + 1, top);
    let name = name.to_string_lossy();
    emit(&line(session, &format!("EE-AIB < {name} n={results} r="), &text));
}

/// A strategy step's view and orders (their `EECPLuaValue` texts).
pub(crate) fn trace_step(session: &super::Session, player: i64, what: &str, view: &[u8], orders: &[u8]) {
    if let Some(text) = step_line(session, player, what, view, orders) {
        emit(&text);
    }
}

fn step_line(session: &super::Session, player: i64, what: &str, view: &[u8], orders: &[u8]) -> Option<String> {
    let level = mode(session);
    if level == 0 {
        return None;
    }
    let mut s = format!("EE-AIB {what} p{player} v={:016x} o={:016x}", fnv64(view), fnv64(orders));
    if level >= 2 {
        s.push(' ');
        s.push_str(&String::from_utf8_lossy(view));
        s.push_str(" -> ");
        s.push_str(&String::from_utf8_lossy(orders));
    }
    Some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binding_trace_output_and_verbosity_are_session_local() {
        let session = |level: &str| {
            let session = super::super::Session::default();
            session.configure(crate::ai::Inputs { binding_trace: Some(level.into()), ..Default::default() });
            session
        };
        let first = session("full");
        let second = session("0");
        let trace = |session: &crate::ai::Session| step_line(session, 2, "step", b"view", b"orders");
        let full = trace(&first).unwrap();
        let hashes = trace(&session("hash")).unwrap();
        assert!(hashes.starts_with("EE-AIB step p2 "));
        assert_eq!(full, format!("{hashes} view -> orders"));
        assert!(trace(&second).is_none());
        trace_step(&second, 2, "step", b"view", b"orders");
        assert!(trace(&session("")).is_none());
        assert!(trace(&super::super::Session::default()).is_none());
        assert_eq!(trace(&first).unwrap(), full);
        assert!(ee_ai_binding_trace_on(&first));
        assert!(!ee_ai_binding_trace_on(&second));
    }

    #[test]
    fn fnv_is_the_standard_one() {
        assert_eq!(fnv64(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv64(b"a"), 0xaf63_dc4c_8601_ec8c);
    }

    #[test]
    fn escapes_quotes_and_bytes() {
        let mut s = String::new();
        escape(&mut s, b"a\"b\\c\n\xff");
        assert_eq!(s, "\"a\\\"b\\\\c\\x0a\\xff\"");
    }
}

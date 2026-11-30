//! The C++ objects' Rust objects by class, without RTTI (R6 WON lobby and network round 45).
//!
//! The library's core table found a C++ object's Rust object of a class with `dynamic_cast` (WONRouting.h
//! `CoreObjectOf`): an op is also a socket op, a connection also a server connection and a queue socket. Each Rust
//! object now enters itself here under its C++ object (the `RefCount*` its constructor is given) and its class when
//! it is made, and leaves when it is freed (the C++ destructors free them), so the game answers the look-up in Rust
//! ([`object_of`], used when the core table has no `object_of`: the game's). The drivers' table keeps the C++
//! look-up (tests/won/drv/won_drv_Routing_hooks.inl): their own classes (SmartRoutingConnection and the stand-ins)
//! enter nothing here.

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::Mutex;

use crate::cppcore::EeWonCoreObject;

#[derive(Default)]
struct Reg {
    /// a C++ object's Rust objects by class
    by_cpp: HashMap<usize, Vec<(u32, usize)>>,
    /// a Rust object's C++ object
    by_obj: HashMap<usize, usize>,
}

static REG: Mutex<Option<Reg>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Reg) -> R) -> R {
    let mut g = REG.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(Reg::default))
}

/// `obj` is the Rust object of the class `kind` of the C++ object `cpp` (nothing for a null one).
pub fn enter(cpp: *mut c_void, kind: EeWonCoreObject, obj: *const c_void) {
    if cpp.is_null() || obj.is_null() {
        return;
    }
    let (cpp, obj) = (cpp as usize, obj as usize);
    with(|r| {
        let v = r.by_cpp.entry(cpp).or_default();
        v.retain(|&(k, _)| k != kind as u32);
        v.push((kind as u32, obj));
        r.by_obj.insert(obj, cpp);
    })
}

/// The Rust object `obj` is freed: it leaves its C++ object's classes.
pub fn leave(obj: *const c_void) {
    if obj.is_null() {
        return;
    }
    let obj = obj as usize;
    with(|r| {
        let Some(cpp) = r.by_obj.remove(&obj) else { return };
        if let Some(v) = r.by_cpp.get_mut(&cpp) {
            v.retain(|&(_, o)| o != obj);
            if v.is_empty() {
                r.by_cpp.remove(&cpp);
            }
        }
    })
}

/// The C++ object of the Rust object `obj` is freed: it leaves with every class (its other entries too).
pub fn leave_object(obj: *const c_void) {
    let cpp = with(|r| r.by_obj.get(&(obj as usize)).copied());
    let Some(cpp) = cpp else { return };
    with(|r| {
        for (_, o) in r.by_cpp.remove(&cpp).unwrap_or_default() {
            r.by_obj.remove(&o);
        }
    })
}

/// The Rust object of the class `kind` of the C++ object `cpp` (null when it is not of the class).
pub fn object_of(cpp: *mut c_void, kind: EeWonCoreObject) -> *mut c_void {
    with(|r| {
        r.by_cpp
            .get(&(cpp as usize))
            .and_then(|v| v.iter().find(|&&(k, _)| k == kind as u32))
            .map_or(std::ptr::null_mut(), |&(_, o)| o as *mut c_void)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enters_finds_and_leaves_by_class() {
        let (cpp, a, b) =
            (0x7000_0010usize as *mut c_void, 0x7000_0100usize as *const c_void, 0x7000_0200usize as *const c_void);
        enter(cpp, EeWonCoreObject::Op, a);
        enter(cpp, EeWonCoreObject::SocketOp, b);
        assert_eq!(object_of(cpp, EeWonCoreObject::Op) as usize, a as usize);
        assert_eq!(object_of(cpp, EeWonCoreObject::SocketOp) as usize, b as usize);
        assert!(object_of(cpp, EeWonCoreObject::Queue).is_null());
        leave(b);
        assert!(object_of(cpp, EeWonCoreObject::SocketOp).is_null());
        assert_eq!(object_of(cpp, EeWonCoreObject::Op) as usize, a as usize);
        leave(a);
        assert!(object_of(cpp, EeWonCoreObject::Op).is_null());
        enter(std::ptr::null_mut(), EeWonCoreObject::Op, a);
        leave(std::ptr::null());
    }
}

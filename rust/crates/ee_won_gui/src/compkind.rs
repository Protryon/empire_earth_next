//! A component's kind as Rust (R6 WON GUI round 45, the component handle): the C++ `Component` and `Container` have
//! no GUI virtuals; each former virtual is a forward into `compobj::ee_won_comp_call`, which dispatches here first.
//!
//! An object's kind is its **layers**, a short list per component, most derived last: each a function that answers
//! the calls its class overrides (and says "not mine" for the rest) and the class's Rust object. A Rust widget's
//! maker pushes its layer and its free pops it, so a call made while the object is being destroyed reaches the
//! base's, as the vtable did; a C++ class that still overrides (the lobby's subclasses until they are Rust kinds)
//! pushes a hook layer from a member (`EE_WON_COMP_HOOKS`, WONLobbyGUI.h). `~Component` drops what is left. Below
//! every layer run the root, container and component levels (compobj.rs).
//!
//! A layer's base is the layers below it: the dispatch keeps a per-thread stack of the layers running, and
//! `ee_won_comp_base` (C++ `Component::BaseCall`, the qualified `Component::X()` calls of the overrides) resumes
//! below the innermost one running on that object.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::Mutex;

use crate::compobj::EeWonCompCall;

/// A layer's function: the call `k` on the component `me` whose layer holds `obj`; it sets `*done = false` for a
/// call its class does not override (the dispatch then asks the layer below).
pub type EeWonLayerFn = Option<
    unsafe extern "C" fn(
        me: *mut c_void,
        obj: *mut c_void,
        k: EeWonCompCall,
        a: isize,
        b: isize,
        c: isize,
        done: *mut bool,
    ) -> isize,
>;

#[derive(Clone, Copy)]
struct Layer {
    f: unsafe extern "C" fn(*mut c_void, *mut c_void, EeWonCompCall, isize, isize, isize, *mut bool) -> isize,
    obj: usize,
}

/// The layers by component (most derived last); a component without layers has no entry.
static LAYERS: Mutex<Option<HashMap<usize, Vec<Layer>>>> = Mutex::new(None);

thread_local! {
    /// The layers running: (component, index of its layer), innermost last.
    static FRAMES: RefCell<Vec<(usize, usize)>> = const { RefCell::new(Vec::new()) };
}

fn with_map<R>(f: impl FnOnce(&mut HashMap<usize, Vec<Layer>>) -> R) -> R {
    let mut g = LAYERS.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(HashMap::new))
}

fn layers_of(me: usize) -> Vec<Layer> {
    with_map(|m| m.get(&me).cloned().unwrap_or_default())
}

/// Pushes a layer on the component `me` (its class's constructor, after its bases').
pub fn push(me: isize, f: EeWonLayerFn, obj: isize) {
    let Some(f) = f else { return };
    with_map(|m| m.entry(me as usize).or_default().push(Layer { f, obj: obj as usize }));
}

/// Pops the most derived layer of `me` that has the function `f` (its class's destructor, before its bases').
pub fn pop(me: isize, f: EeWonLayerFn) {
    let Some(f) = f else { return };
    with_map(|m| {
        if let Some(v) = m.get_mut(&(me as usize)) {
            if let Some(i) = v.iter().rposition(|l| l.f as usize == f as usize) {
                v.remove(i);
            }
            if v.is_empty() {
                m.remove(&(me as usize));
            }
        }
    });
}

/// Pops the most derived layer of `me` that holds the object `obj`.
pub fn pop_obj(me: isize, obj: isize) {
    with_map(|m| {
        if let Some(v) = m.get_mut(&(me as usize)) {
            if let Some(i) = v.iter().rposition(|l| l.obj == obj as usize) {
                v.remove(i);
            }
            if v.is_empty() {
                m.remove(&(me as usize));
            }
        }
    });
}

/// Pops the layer that holds the Rust object `obj`, whichever component it is on (a family's free, which has only
/// its object).
pub fn pop_any(obj: isize) {
    if obj == 0 {
        return;
    }
    with_map(|m| {
        let key = m.iter().find(|(_, v)| v.iter().any(|l| l.obj == obj as usize)).map(|(k, _)| *k);
        if let Some(k) = key {
            let v = m.get_mut(&k).expect("compkind: the key just found");
            if let Some(i) = v.iter().rposition(|l| l.obj == obj as usize) {
                v.remove(i);
            }
            if v.is_empty() {
                m.remove(&k);
            }
        }
    });
}

/// Pushes the layer of a Rust widget object in the game (its maker; the drivers' worlds dispatch in C++).
pub fn push_game(me: *mut c_void, f: EeWonLayerFn, obj: *const c_void) {
    if crate::compobj::is_real_game() {
        push(me as isize, f, obj as isize);
    }
}

/// A Rust widget family's layer function `$name` over its object type and its call function: the component calls its
/// class overrides, each mapped to the family's call with the same arguments (the C++ forwards' order).
macro_rules! comp_layer {
    ($name:ident, $obj:ty, $call:path, { $($k:ident => $v:expr),* $(,)? }) => {
        unsafe extern "C" fn $name(
            _me: *mut ::std::ffi::c_void,
            obj: *mut ::std::ffi::c_void,
            k: $crate::compobj::EeWonCompCall,
            a: isize,
            b: isize,
            c: isize,
            done: *mut bool,
        ) -> isize {
            use $crate::compobj::EeWonCompCall as K;
            let v = match k {
                $(K::$k => $v,)*
                _ => {
                    // SAFETY: the dispatch's flag
                    unsafe { *done = false };
                    return 0;
                }
            };
            // SAFETY: the layer's object, live while its layer is pushed
            unsafe { $call(obj as *const $obj, v, a, b, c) }
        }
    };
}
pub(crate) use comp_layer;

/// Pushes a C++ hook layer (`EE_WON_COMP_HOOKS`'s member).
#[no_mangle]
pub extern "C" fn ee_won_comp_layer_push(me: *mut c_void, f: EeWonLayerFn) {
    push(me as isize, f, 0);
}

/// Pops a C++ hook layer (the member's destructor).
#[no_mangle]
pub extern "C" fn ee_won_comp_layer_pop(me: *mut c_void, f: EeWonLayerFn) {
    pop(me as isize, f);
}

/// Drops every layer left on a component (`~Component`).
#[no_mangle]
pub extern "C" fn ee_won_comp_layers_drop(me: *mut c_void) {
    with_map(|m| m.remove(&(me as usize)));
}

/// Runs the call on the layers of `me` from index `top` down (exclusive of `top` itself when `skip`): the answer of
/// the first that overrides it, None when none does.
fn run_from(me: isize, layers: &[Layer], top: usize, k: EeWonCompCall, a: isize, b: isize, c: isize) -> Option<isize> {
    for i in (0..top).rev() {
        let l = layers[i];
        let mut done = true;
        FRAMES.with(|s| s.borrow_mut().push((me as usize, i)));
        // SAFETY: a layer's function with its component and object (live while the layer is pushed)
        let r = unsafe { (l.f)(me as *mut c_void, l.obj as *mut c_void, k, a, b, c, &mut done) };
        FRAMES.with(|s| s.borrow_mut().pop());
        if done {
            return Some(r);
        }
    }
    None
}

/// The call on the layers of `me` (the dispatch's first step): the most derived layer's answer, None when no layer
/// overrides it.
pub fn dispatch(me: isize, k: EeWonCompCall, a: isize, b: isize, c: isize) -> Option<isize> {
    let layers = layers_of(me as usize);
    if layers.is_empty() {
        return None;
    }
    run_from(me, &layers, layers.len(), k, a, b, c)
}

/// The call on the layers of `me` below the innermost layer running on it (none when none is running): a base
/// call. None when no layer below overrides it.
pub fn below(me: isize, k: EeWonCompCall, a: isize, b: isize, c: isize) -> Option<isize> {
    let layers = layers_of(me as usize);
    let top = FRAMES.with(|s| s.borrow().iter().rev().find(|f| f.0 == me as usize).map(|f| f.1));
    // (a call with no layer of `me` running, an override called by its C++ type, resumes under every layer)
    let top = top.unwrap_or(0).min(layers.len());
    run_from(me, &layers, top, k, a, b, c)
}

/// Whether `me` has a layer.
pub fn has_layers(me: isize) -> bool {
    with_map(|m| m.contains_key(&(me as usize)))
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe extern "C" fn paints(_me: *mut c_void, obj: *mut c_void, k: EeWonCompCall, a: isize, _b: isize, _c: isize, done: *mut bool) -> isize {
        if k != EeWonCompCall::Paint {
            // SAFETY: the dispatch's flag
            unsafe { *done = false };
            return 0;
        }
        obj as isize * 10 + a
    }
    unsafe extern "C" fn base_paints(me: *mut c_void, _obj: *mut c_void, k: EeWonCompCall, a: isize, _b: isize, _c: isize, done: *mut bool) -> isize {
        if k != EeWonCompCall::Paint {
            // SAFETY: the dispatch's flag
            unsafe { *done = false };
            return 0;
        }
        1000 + below(me as isize, k, a, 0, 0).unwrap_or(-1)
    }

    #[test]
    fn the_most_derived_layer_answers_and_calls_its_base() {
        let me = 0x5a5a0;
        push(me, Some(paints), 3);
        assert_eq!(dispatch(me, EeWonCompCall::Paint, 4, 0, 0), Some(34));
        assert_eq!(dispatch(me, EeWonCompCall::MouseExit, 0, 0, 0), None);
        push(me, Some(base_paints), 0);
        assert_eq!(dispatch(me, EeWonCompCall::Paint, 4, 0, 0), Some(1034));
        pop(me, Some(base_paints));
        assert_eq!(dispatch(me, EeWonCompCall::Paint, 1, 0, 0), Some(31));
        pop_obj(me, 3);
        assert!(!has_layers(me));
        assert_eq!(dispatch(me, EeWonCompCall::Paint, 1, 0, 0), None);
    }
}

//! Registry for the game's UI forms and manager.
//!
//! Constructors register a typed handle with [`put_ref`] and destructors remove it with [`forget_cpp`].
//! Lookups release the registry lock before calling an object so callbacks can re-enter the registry.

use core::any::Any;
use core::ffi::c_void;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::formobj::{ee_ui_form_call, EeUiFormCall, FormRef};
#[cfg(test)]
use crate::groupobj::{EeUiEntityGroup, EeUiEntityGroupCall};
use crate::managerobj::{ee_ui_manager_call, EeUiManagerCall, ManagerRef};
#[cfg(test)]
use crate::obj::EeUiOp;

/// What a registered Rust object is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// `UIForm`'s [`EeUiForm`].
    Form,
    /// `UIManager`'s [`EeUiManager`].
    Manager,
    /// `UIEntityGroup`'s [`EeUiEntityGroup`].
    #[cfg(test)]
    Group,
    /// `UIHotKey`'s [`EeUiHotKey`](crate::hotkeyobj::EeUiHotKey).
    HotKey,
}

/// The C++ pointer of a toolkit object (`UIForm*`, `UIControl*`, ...).
pub type Cpp = *mut c_void;

struct Registry {
    /// (C++ object, kind) -> typed shared Rust object (`Arc<T>`).
    refs: BTreeMap<(usize, Kind), Arc<dyn Any + Send + Sync>>,
    /// The last manager made (the game makes one: `gUIManager`), for a call with no form.
    manager: usize,
}

static REGISTRY: Mutex<Registry> = Mutex::new(Registry { refs: BTreeMap::new(), manager: 0 });

fn registry() -> std::sync::MutexGuard<'static, Registry> {
    REGISTRY.lock().unwrap_or_else(|e| e.into_inner())
}

/// Records that the C++ object `cpp` has the typed Rust object `obj` of `kind`.
pub(crate) fn put_ref<T: Any + Send + Sync + 'static>(kind: Kind, cpp: *const c_void, obj: Arc<T>) {
    if cpp.is_null() {
        return;
    }
    let mut r = registry();
    r.refs.insert((cpp as usize, kind), obj);
    if kind == Kind::Manager {
        r.manager = cpp as usize;
    }
}

/// A constructor's new typed object `obj`, recorded for its C++ object `cpp` ([`put_ref`]) and handed back.
pub(crate) fn made_ref<T: Any + Send + Sync + 'static>(kind: Kind, cpp: *mut c_void, obj: Arc<T>) -> Arc<T> {
    put_ref(kind, cpp, obj.clone());
    obj
}

/// Drops the typed Rust object for `(cpp, kind)` from the registry.
pub(crate) fn forget_cpp(kind: Kind, cpp: *const c_void) {
    if cpp.is_null() {
        return;
    }
    let mut r = registry();
    r.refs.remove(&(cpp as usize, kind));
    if kind == Kind::Manager && r.manager == cpp as usize {
        r.manager = 0;
    }
}

/// Looks up the typed Rust object of `kind` for `cpp` (logging a lookup check line when enabled).
pub fn get_ref<T: Any + Send + Sync + 'static>(kind: Kind, cpp: *const c_void) -> Option<Arc<T>> {
    if cpp.is_null() {
        return None;
    }
    let found = registry().refs.get(&(cpp as usize, kind)).cloned().and_then(|o| o.downcast::<T>().ok());
    check(kind, cpp, found.is_some());
    found
}

/// Whether the object is registered for this kind.
pub fn is(kind: Kind, cpp: *const c_void) -> bool {
    if cpp.is_null() {
        return false;
    }
    if kind == Kind::HotKey {
        return crate::hotkeyobj::hotkey(crate::hotkey::HotKey(cpp.addr())).is_some();
    }
    registry().refs.contains_key(&(cpp as usize, kind))
}

// ---- the lookup check (round 3): `EE_DIRECT_CHECK=<file>` logs every lookup of a C++ object, found or missing,
// under the screens' op that made it ([`check_op`]); a missing non-NULL object of the kind an op expects is the
// bug class of round 2's backgrounds (a registry keyed by another pointer)

static CHECK: std::sync::OnceLock<Option<Mutex<std::fs::File>>> = std::sync::OnceLock::new();

fn check_file() -> Option<&'static Mutex<std::fs::File>> {
    CHECK
        .get_or_init(|| std::env::var_os("EE_DIRECT_CHECK").and_then(|p| std::fs::File::create(p).ok()).map(Mutex::new))
        .as_ref()
}

fn check_line(line: &str) {
    if let Some(f) = check_file() {
        use std::io::Write;
        let _ = writeln!(f.lock().unwrap_or_else(|e| e.into_inner()), "{line}");
    }
}

fn check(kind: Kind, cpp: *const c_void, found: bool) {
    if check_file().is_some() {
        check_line(&format!("{} {kind:?} {:#x}", if found { "found" } else { "MISSING" }, cpp as usize));
    }
}

/// The lookup check's op line: the screens' op `op` (an `EE_SCREENS_*` number) on `form` starts.
pub fn check_op(what: &str, op: u32) {
    if check_file().is_some() {
        check_line(&format!("{what} {op:#x}"));
    }
}

/// The manager a call on `form` uses: the form's (`GetManager()`), the game's for no form.
pub fn manager_of(form: Cpp) -> Cpp {
    if form.is_null() {
        return registry().manager as Cpp;
    }
    form_call(form, EeUiFormCall::Manager, 0, 0) as Cpp
}

fn buf() -> [f32; 4] {
    [0.0; 4]
}

// ---- the inward calls, by C++ pointer (0 / nothing for an unknown object, where the C++ would have crashed)

/// One of `UIManager`'s methods on the manager `manager`.
pub fn manager_call(manager: Cpp, call: EeUiManagerCall, a: isize, b: isize, c: isize) -> isize {
    manager_call_f(manager, call, a, b, c, &mut buf())
}

/// The Rust `UIManager` for `manager`, if registered.
pub fn manager(manager: Cpp) -> Option<ManagerRef> {
    get_ref(Kind::Manager, manager)
}

/// One of `UIManager`'s methods on the manager `manager`, with the float buffer `f`.
pub fn manager_call_f(manager: Cpp, call: EeUiManagerCall, a: isize, b: isize, c: isize, f: &mut [f32; 4]) -> isize {
    let Some(m) = self::manager(manager) else {
        return 0;
    };
    // SAFETY: a live manager (registered between its construction and destruction)
    unsafe { ee_ui_manager_call(&m, call, a, b, c, f.as_mut_ptr()) }
}

/// The manager's `GetFormByID(id)`.
pub fn form_by_id(manager: Cpp, id: u32) -> Cpp {
    self::manager(manager).map_or(core::ptr::null_mut(), |m| m.form_by_id(id))
}

/// The manager's `GetCurrentForm()`, or null if the stack is empty.
pub fn manager_current_form(manager: Cpp) -> Cpp {
    self::manager(manager).map_or(core::ptr::null_mut(), |m| m.current_form_ptr())
}

/// The Rust `UIForm` for `form`, if registered.
pub fn form(form: Cpp) -> Option<FormRef> {
    get_ref(Kind::Form, form)
}

/// The form's current screen rectangle, if registered.
pub fn form_rect(form: Cpp) -> Option<crate::rect::UiRect> {
    self::form(form).map(|o| o.rectangle())
}

/// One of `UIForm`'s methods on `form`, with the float buffer `f`.
pub fn form_call_f(form: Cpp, call: EeUiFormCall, a: isize, b: isize, f: &mut [f32; 4]) -> isize {
    let Some(o) = self::form(form) else {
        return 0;
    };
    // SAFETY: a live form
    unsafe { ee_ui_form_call(&o, call, a, b, f.as_mut_ptr()) }
}

/// One of `UIForm`'s methods on `form`.
pub fn form_call(form: Cpp, call: EeUiFormCall, a: isize, b: isize) -> isize {
    form_call_f(form, call, a, b, &mut buf())
}

/// The form's `GetControl(index)`.
#[cfg(test)]
fn control(form: Cpp, index: u32) -> Cpp {
    form_call(form, EeUiFormCall::Control, index as isize, 0) as Cpp
}

/// The form's current mouse location `(x, y)`, if registered.
pub fn form_mouse_location(form: Cpp) -> Option<(f32, f32)> {
    self::form(form).map(|o| o.mouse_location())
}

/// The Rust `UIHotKey` for `key`, if registered.
pub fn hotkey(key: Cpp) -> Option<crate::hotkeyobj::HotKeyRef> {
    let found = crate::hotkeyobj::hotkey(crate::hotkey::HotKey(key.addr()));
    if !key.is_null() {
        check(Kind::HotKey, key, found.is_some());
    }
    found
}

/// One of `UIEntityGroup`'s methods on the group `group`.
#[cfg(test)]
pub fn group_call(group: Cpp, call: EeUiEntityGroupCall, a: isize) -> isize {
    get_ref::<EeUiEntityGroup>(Kind::Group, group).map_or(0, |g| g.call(call, a))
}

/// `UITextLabel::SetText(long)`'s text: `PlatIToA(value, 10)` (the sign, then the decimal digits).
pub fn label_number_text(value: i32) -> Vec<u8> {
    let mut t = value.to_string().into_bytes();
    t.push(0);
    t
}

/// A text as the C++'s `UWideString(std::string(bytes).c_str())` passes it on: cut at its first NUL, NUL-ended.
pub fn c_text(text: &[u8]) -> Vec<u8> {
    let n = text.iter().position(|&b| b == 0).unwrap_or(text.len());
    let mut t = text[..n].to_vec();
    t.push(0);
    t
}

/// The NUL-terminated bytes at `p` (none for NULL).
///
/// # Safety
/// `p` is NULL or a live NUL-terminated string.
pub unsafe fn c_bytes(p: *const c_void) -> Vec<u8> {
    if p.is_null() {
        return Vec::new();
    }
    // SAFETY: the contract
    unsafe { core::ffi::CStr::from_ptr(p as *const core::ffi::c_char) }.to_bytes().to_vec()
}

#[cfg(test)]
#[path = "direct_tests.rs"]
mod tests;

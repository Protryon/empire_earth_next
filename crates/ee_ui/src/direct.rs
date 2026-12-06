//! The direct path from the game's Rust to the toolkit's objects (R6 game screens B, round 2).
//!
//! Every toolkit class the game's screens call is a C++ shell over a Rust object (`mRust`, or the record its base
//! is). The screens' Rust (`ee_screens`) holds only the C++ pointers the toolkit hands out (a form, a control, a
//! group, a background), and used to make one C++ hop per call (`EEScreens.cpp`'s host cases) for the C++ forwarder
//! to reach the Rust object again. This module closes the loop: each Rust object's constructor records its C++
//! object here ([`put`], the destructor [`forget`]s it), so a Rust caller turns a C++ pointer into the Rust object
//! and makes the same inward call the C++ forwarder makes (`ee_ui_*_call` with the same arguments).
//!
//! The virtuals a game class may override (`SetDisplayMode`, `SetDirty`, `ReleaseCapturedMouse`, `SetBgOpacity`,
//! `TabbedTo`) still go through the C++ object: [`control_virtual`] is an op on the control record's host
//! (`UIControl::HostOp`), which makes the virtual call, so an override runs.
//!
//! Lookups hold the registry's lock only for the lookup: no lock is held across a call into an object (the calls
//! out re-enter, and may make or destroy controls).

use core::any::Any;
use core::ffi::{c_ulong, c_void};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::bgobj::{ee_ui_bg_call, EeUiBackgroundFields, EeUiBgCall};
use crate::buttonobj::{ee_ui_button_call, EeUiButton, EeUiButtonCall};
use crate::comboobj::{ee_ui_combo_call, EeUiCombo, EeUiComboCall};
use crate::controlobj::{ee_ui_control_call, EeUiControlCall, EeUiControlFields};
use crate::editobj::{ee_ui_edit_call, EeUiEdit, EeUiEditCall};
use crate::formobj::{ee_ui_form_call, EeUiForm, EeUiFormCall};
use crate::graphobj::EeUiGraph;
use crate::groupobj::{EeUiEntityGroup, EeUiEntityGroupCall};
use crate::labelobj::{ee_ui_label_call, EeUiLabel, EeUiLabelCall};
use crate::listobj::{ee_ui_list_call, EeUiList, EeUiListCall};
use crate::managerobj::{ee_ui_manager_call, EeUiManager, EeUiManagerCall};
use crate::obj::EeUiOp;
use crate::sliderobj::{EeUiSlider, EeUiSliderCall};
use crate::statusobj::{EeUiStatusBar, EeUiStatusBarCall};

/// What a registered Rust object is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// `UIForm`'s [`EeUiForm`].
    Form,
    /// `UIManager`'s [`EeUiManager`].
    Manager,
    /// `UIEntityGroup`'s [`EeUiEntityGroup`].
    Group,
    /// `UIBackground`'s base record ([`EeUiBackgroundFields`]).
    Background,
    /// `UIControl`'s base record ([`EeUiControlFields`]).
    Control,
    /// `UIButton`'s [`EeUiButton`] (and its subclasses': check box, radio button, blinking button...).
    Button,
    /// `UIComboBox`'s [`EeUiCombo`].
    Combo,
    /// `UITextLabel`'s [`EeUiLabel`].
    Label,
    /// `UIEditBox`'s [`EeUiEdit`].
    Edit,
    /// `UISlider`'s [`EeUiSlider`].
    Slider,
    /// `UIGraph`'s [`EeUiGraph`] (the line graph's and the post-game summary's).
    Graph,
    /// `UIListBox<T>`'s [`EeUiList`] (every instantiation; its lines too, UI round 15).
    List,
    /// `UIStatusBar`'s [`EeUiStatusBar`].
    StatusBar,
    /// `UIScrollBar`'s [`EeUiScrollBar`](crate::scrollbarobj::EeUiScrollBar).
    ScrollBar,
    /// `UIControlsTable`'s [`EeUiControlsTable`](crate::tableobj::EeUiControlsTable).
    Table,
    /// `UIHotKey`'s record ([`EeUiHotKeyFields`](crate::hotkeyobj::EeUiHotKeyFields)).
    HotKey,
    /// `UIFileListBox`'s and `UIFileComboBox`'s [`EeUiFileList`](crate::filelistobj::EeUiFileList) (their own `mRust`).
    FileList,
}

/// The C++ pointer of a toolkit object (`UIForm*`, `UIControl*`, ...).
pub type Cpp = *mut c_void;

struct Registry {
    /// (C++ object, kind) -> the Rust object (legacy raw records: Background, Control, HotKey, and unconverted families).
    by_cpp: BTreeMap<(usize, Kind), usize>,
    /// (Rust object, kind) -> the C++ object (only for Background and HotKey).
    by_obj: BTreeMap<(usize, Kind), usize>,
    /// (C++ object, kind) -> typed shared Rust object (`Arc<T>`).
    refs: BTreeMap<(usize, Kind), Arc<dyn Any + Send + Sync>>,
    /// The last manager made (the game makes one: `gUIManager`), for a call with no form.
    manager: usize,
}

static REGISTRY: Mutex<Registry> =
    Mutex::new(Registry { by_cpp: BTreeMap::new(), by_obj: BTreeMap::new(), refs: BTreeMap::new(), manager: 0 });

fn registry() -> std::sync::MutexGuard<'static, Registry> {
    REGISTRY.lock().unwrap_or_else(|e| e.into_inner())
}

/// Records that the C++ object `cpp` has the Rust object `obj` of `kind` (its constructor's step).
pub fn put(kind: Kind, cpp: *const c_void, obj: *const c_void) {
    if cpp.is_null() || obj.is_null() {
        return;
    }
    let mut r = registry();
    if let Some(old) = r.by_cpp.insert((cpp as usize, kind), obj as usize) {
        r.by_obj.remove(&(old, kind));
    }
    r.by_obj.insert((obj as usize, kind), cpp as usize);
    if kind == Kind::Manager {
        r.manager = cpp as usize;
    }
}

/// A constructor's new object `obj`, recorded for its C++ object `cpp` ([`put`]) and handed back.
pub fn made<T>(kind: Kind, cpp: *mut c_void, obj: *mut T) -> *mut T {
    put(kind, cpp, obj as *const c_void);
    obj
}

/// The list box `control`'s Rust list (`None` for another control). The registry holds a list's handle (a
/// `HandleTable` index, not an address): never dereference [`find`]`(Kind::List, ..)`, resolve it here.
pub fn list(control: Cpp) -> Option<std::sync::Arc<crate::listobj::EeUiList>> {
    crate::listobj::get_list(find(Kind::List, control) as *const crate::listobj::EeUiList)
}

/// A string list's owned `GEText*` (`0`: `mText`, `1`: `mCopiedText`).
pub fn list_text(control: Cpp, index: usize) -> usize {
    let o = find(Kind::List, control) as *const crate::listobj::EeUiList;
    crate::listobj::list_text_at(o, index)
}

/// A string list's `mCopyLineArray[index]` (`UWideString*`).
pub fn list_copy_line(control: Cpp, index: usize) -> usize {
    let o = find(Kind::List, control) as *const crate::listobj::EeUiList;
    crate::listobj::list_copy_line_at(o, index)
}

/// Drops the Rust object `obj` of `kind` from the registry (its destructor's step; nothing when unknown).
pub fn forget(kind: Kind, obj: *const c_void) {
    let mut r = registry();
    let Some(cpp) = r.by_obj.remove(&(obj as usize, kind)) else {
        return;
    };
    if r.by_cpp.get(&(cpp, kind)) == Some(&(obj as usize)) {
        r.by_cpp.remove(&(cpp, kind));
    }
    if kind == Kind::Manager && r.manager == cpp {
        r.manager = 0;
    }
}

/// Records that the C++ object `cpp` has the typed Rust object `obj` of `kind`.
pub fn put_ref<T: Any + Send + Sync + 'static>(kind: Kind, cpp: *const c_void, obj: Arc<T>) {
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
pub fn made_ref<T: Any + Send + Sync + 'static>(kind: Kind, cpp: *mut c_void, obj: Arc<T>) -> Arc<T> {
    put_ref(kind, cpp, obj.clone());
    obj
}

/// Drops the typed Rust object for `(cpp, kind)` from the registry.
pub fn forget_cpp(kind: Kind, cpp: *const c_void) {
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

/// Looks up the typed Rust object of `kind` for `cpp` without logging a lookup check line.
pub fn peek_ref<T: Any + Send + Sync + 'static>(kind: Kind, cpp: *const c_void) -> Option<Arc<T>> {
    if cpp.is_null() {
        return None;
    }
    registry().refs.get(&(cpp as usize, kind)).cloned().and_then(|o| o.downcast::<T>().ok())
}

/// Whether the C++ object `cpp` has a Rust object of `kind` (no lookup check line: a dispatch by kind asks it of
/// every control).
pub fn is(kind: Kind, cpp: *const c_void) -> bool {
    if cpp.is_null() {
        return false;
    }
    let r = registry();
    r.refs.contains_key(&(cpp as usize, kind)) || r.by_cpp.contains_key(&(cpp as usize, kind))
}

/// The Rust object of `kind` the C++ object `cpp` has, or NULL.
pub fn find(kind: Kind, cpp: *const c_void) -> *mut c_void {
    if cpp.is_null() {
        return core::ptr::null_mut();
    }
    let o = registry().by_cpp.get(&(cpp as usize, kind)).map_or(core::ptr::null_mut(), |&o| o as *mut c_void);
    check(kind, cpp, !o.is_null());
    o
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

/// `UIBackground`'s constructor's step: the background `cpp` (the `UIBackground*` the forms hold; its record's own
/// host object is the record) has the record `rec`.
///
/// # Safety
/// `rec` is the live record of `cpp`.
pub unsafe fn ee_ui_direct_background(rec: *mut EeUiBackgroundFields, cpp: *mut c_void) {
    put(Kind::Background, cpp, rec as *const c_void);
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

/// One of `UIManager`'s methods on the manager `manager`, with the float buffer `f`.
pub fn manager_call_f(manager: Cpp, call: EeUiManagerCall, a: isize, b: isize, c: isize, f: &mut [f32; 4]) -> isize {
    let m = find(Kind::Manager, manager) as *const EeUiManager;
    if m.is_null() {
        return 0;
    }
    // SAFETY: a live manager (registered between its construction and destruction)
    unsafe { ee_ui_manager_call(m, call, a, b, c, f.as_mut_ptr()) }
}

/// The C++ object of the Rust object `obj` of `kind` (a background's `UIBackground*` from its record), or NULL.
pub fn cpp_of(kind: Kind, obj: *const c_void) -> Cpp {
    registry().by_obj.get(&(obj as usize, kind)).map_or(core::ptr::null_mut(), |&c| c as Cpp)
}

/// The manager's `GetFormByID(id)`.
pub fn form_by_id(manager: Cpp, id: c_ulong) -> Cpp {
    manager_call(manager, EeUiManagerCall::FormById, id as isize, 0, 0) as Cpp
}

/// One of `UIForm`'s methods on `form`, with the float buffer `f`.
pub fn form_call_f(form: Cpp, call: EeUiFormCall, a: isize, b: isize, f: &mut [f32; 4]) -> isize {
    let o = find(Kind::Form, form) as *const EeUiForm;
    if o.is_null() {
        return 0;
    }
    // SAFETY: a live form
    unsafe { ee_ui_form_call(o, call, a, b, f.as_mut_ptr()) }
}

/// One of `UIForm`'s methods on `form`.
pub fn form_call(form: Cpp, call: EeUiFormCall, a: isize, b: isize) -> isize {
    form_call_f(form, call, a, b, &mut buf())
}

/// The form's `GetControl(index)`.
pub fn control(form: Cpp, index: c_ulong) -> Cpp {
    form_call(form, EeUiFormCall::Control, index as isize, 0) as Cpp
}

/// The control's record, or NULL.
pub fn fields(control: Cpp) -> *mut EeUiControlFields {
    find(Kind::Control, control) as *mut EeUiControlFields
}

/// One of `UIControl`'s base methods on `control`.
pub fn control_call(control: Cpp, call: EeUiControlCall, a: isize, b: isize) -> isize {
    control_call_f(control, call, a, b, &mut buf())
}

/// One of `UIControl`'s base methods on `control`, with the float buffer `f`.
pub fn control_call_f(control: Cpp, call: EeUiControlCall, a: isize, b: isize, f: &mut [f32; 4]) -> isize {
    let r = fields(control);
    if r.is_null() {
        return 0;
    }
    // SAFETY: a live control record
    unsafe { ee_ui_control_call(r, call, a, b, f.as_mut_ptr()) }
}

/// An op on the control's C++ object through its record's host (`UIControl::HostOp`): the virtuals (`SetDirty`,
/// `SetDisplayMode`, `ReleaseMouse`, `SetBgOpacity`, `CtlTabbedTo`) and the event references (`FormEventCall`).
pub fn control_virtual(control: Cpp, op: EeUiOp, a: isize, b: isize, f: &mut [f32; 4]) -> isize {
    let r = fields(control);
    if r.is_null() {
        return 0;
    }
    // SAFETY: a live control record; the host is read before the call (it may re-enter)
    let (host, cpp) = unsafe { ((*r).mHost, (*r).mCpp) };
    match host {
        // SAFETY: the record's host and its object
        Some(h) => unsafe { h(cpp, op, a, b, 0, 0, f.as_mut_ptr()) },
        None => 0,
    }
}

/// A field of the control's record (`GetId()`, `GetIndex()`...), read afresh.
/// `dynamic_cast<T*>(control) != NULL` for `class`'s `T`, by the control's kind (LLE/UI round 10's
/// [`EeUiControlKind::is_a`]; false for NULL or an unregistered control).
pub fn control_is(control: Cpp, class: crate::controlobj::EeUiControlKind) -> bool {
    with_fields(control, |r| r.mControlKind.is_a(class)).unwrap_or(false)
}

pub fn with_fields<R>(control: Cpp, read: impl FnOnce(&mut EeUiControlFields) -> R) -> Option<R> {
    let r = fields(control);
    if r.is_null() {
        return None;
    }
    // SAFETY: a live control record; no call out while the reference lives
    Some(read(unsafe { &mut *r }))
}

/// One of `UIButton`'s (or a subclass's) methods; `None` when `control` is not a button.
pub fn button_call(control: Cpp, call: EeUiButtonCall, a: isize, b: isize) -> Option<isize> {
    let o = get_ref::<EeUiButton>(Kind::Button, control)?;
    let mut f = buf();
    // SAFETY: a live button
    Some(unsafe { ee_ui_button_call(&o, call, a, b, f.as_mut_ptr()) })
}
/// One of `UIComboBox`'s methods; `None` when `control` is not a combo box.
pub fn combo_call(control: Cpp, call: EeUiComboCall, a: isize, b: isize) -> Option<isize> {
    let o = get_ref::<EeUiCombo>(Kind::Combo, control)?;
    let mut f = buf();
    // SAFETY: a live combo box
    Some(unsafe { ee_ui_combo_call(&o, call, a, b, f.as_mut_ptr()) })
}

/// One of `UIComboBox`'s methods with the float buffer `f`; `None` when `control` is not a combo box.
pub fn combo_call_f(control: Cpp, call: EeUiComboCall, a: isize, b: isize, f: &mut [f32; 4]) -> Option<isize> {
    let o = get_ref::<EeUiCombo>(Kind::Combo, control)?;
    // SAFETY: a live combo box
    Some(unsafe { ee_ui_combo_call(&o, call, a, b, f.as_mut_ptr()) })
}

/// `combo->GetCurrentSelection(out)` (0 on success, 9 when -1 or not a combo box).
///
/// # Safety
/// `out` is writable.
pub unsafe fn combo_current_selection(control: Cpp, out: *mut c_ulong) -> core::ffi::c_long {
    match get_ref::<EeUiCombo>(Kind::Combo, control) {
        // SAFETY: the contract
        Some(c) => unsafe { crate::comboobj::ee_ui_combo_current_selection(&c, out) },
        None => {
            // SAFETY: the contract
            unsafe { *out = c_ulong::MAX };
            9
        }
    }
}

/// `combo->GetGEText()` (NULL when `control` is not a combo box).
pub fn combo_ge_text(control: Cpp) -> *mut c_void {
    get_ref::<EeUiCombo>(Kind::Combo, control)
        .map_or(core::ptr::null_mut(), |c| crate::comboobj::ee_ui_combo_ge_text(&c))
}
/// One of `UITextLabel`'s methods; `None` when `control` is not a label.
pub fn label_call(control: Cpp, call: EeUiLabelCall, a: isize, b: isize) -> Option<isize> {
    let o = get_ref::<EeUiLabel>(Kind::Label, control)?;
    let mut f = buf();
    // SAFETY: a live label
    Some(unsafe { ee_ui_label_call(&o, call, a, b, f.as_mut_ptr()) })
}
/// One of `UISlider`'s methods; `None` when `control` is not a slider.
pub fn slider_call(control: Cpp, call: EeUiSliderCall, a: isize, b: isize) -> Option<isize> {
    let o = get_ref::<EeUiSlider>(Kind::Slider, control)?;
    let mut f = buf();
    Some(o.call_f(call, a, b, &mut f))
}

/// One of `UIButton`'s (or a subclass's) methods with the float buffer `f`; `None` when `control` is not a button.
pub fn button_call_f(control: Cpp, call: EeUiButtonCall, a: isize, b: isize, f: &mut [f32; 4]) -> Option<isize> {
    let o = get_ref::<EeUiButton>(Kind::Button, control)?;
    // SAFETY: a live button
    Some(unsafe { ee_ui_button_call(&o, call, a, b, f.as_mut_ptr()) })
}

/// `control->SetBgOpacity(v[0])` (`color` false) or `SetBgColor(GEColor(v[0], v[1], v[2]))`: the override of the
/// control's kind, else UIControl's (the C++ inline's `ee_ui_control_virt`; only toolkit classes override them).
/// (lle_chains.rs `virt_bg`'s dispatch: a combo box ignores both, a scroll bar has its own.)
pub fn control_set_bg(control: Cpp, color: bool, mut v: [f32; 4]) {
    use crate::scrollbarobj::{ee_ui_scroll_bar_call_f, EeUiScrollBar, EeUiScrollBarCall as B};
    if is(Kind::Combo, control) {
        return;
    }
    if is(Kind::ScrollBar, control) {
        if let Some(bar) = get_ref::<EeUiScrollBar>(Kind::ScrollBar, control) {
            let call = if color { B::SetBgColor } else { B::SetBgOpacity };
            ee_ui_scroll_bar_call_f(&bar, call, 0, 0, &v);
        }
        return;
    }
    let call = if color { EeUiControlCall::SetBgColor } else { EeUiControlCall::SetBgOpacity };
    control_call_f(control, call, 0, 0, &mut v);
}

/// One of `UITextLabel`'s methods with the float buffer `f`; `None` when `control` is not a label.
pub fn label_call_f(control: Cpp, call: EeUiLabelCall, a: isize, b: isize, f: &mut [f32; 4]) -> Option<isize> {
    let o = get_ref::<EeUiLabel>(Kind::Label, control)?;
    // SAFETY: a live label
    Some(unsafe { ee_ui_label_call(&o, call, a, b, f.as_mut_ptr()) })
}

/// One of `UIStatusBar`'s methods with the float buffer `f`; `None` when `control` is not a status bar.
pub fn status_call(control: Cpp, call: EeUiStatusBarCall, a: isize, b: isize, f: &mut [f32; 4]) -> Option<isize> {
    let o = get_ref::<EeUiStatusBar>(Kind::StatusBar, control)?;
    Some(crate::statusobj::ee_ui_status_bar_call_f(&o, call, a, b, f))
}

/// One of `UIEditBox`'s methods; `None` when `control` is not an edit box.
pub fn edit_call(control: Cpp, call: EeUiEditCall, a: isize, b: isize) -> Option<isize> {
    let o = get_ref::<EeUiEdit>(Kind::Edit, control)?;
    let mut f = buf();
    // SAFETY: a live edit box
    Some(unsafe { ee_ui_edit_call(&o, call, a, b, 0, 0, f.as_mut_ptr()) })
}

/// One of `UIEntityGroup`'s methods on the group `group`.
pub fn group_call(group: Cpp, call: EeUiEntityGroupCall, a: isize) -> isize {
    get_ref::<EeUiEntityGroup>(Kind::Group, group).map_or(0, |g| g.call(call, a))
}

/// One of `UIBackground`'s methods on the background `background`.
pub fn background_call(background: Cpp, call: EeUiBgCall, a: isize, b: isize) -> isize {
    let r = find(Kind::Background, background) as *mut EeUiBackgroundFields;
    if r.is_null() {
        return 0;
    }
    let mut f = buf();
    // SAFETY: a live background record
    unsafe { ee_ui_bg_call(r, call, a, b, f.as_mut_ptr()) }
}

/// One of `UIListBox`'s methods on the list `control`; `None` when `control` is not a list box.
pub fn list_call(control: Cpp, call: EeUiListCall, a: isize, b: isize) -> Option<isize> {
    let o = find(Kind::List, control) as *const EeUiList;
    if o.is_null() {
        return None;
    }
    let mut f = buf();
    // SAFETY: a live list box
    Some(unsafe { ee_ui_list_call(o, call, a, b, f.as_mut_ptr()) })
}

/// An op on the list `control`: the lines' count, text and selection answered by the Rust list, the virtuals
/// through its per-type host (`UIListBoxRust<T>::Op`); the result and the float buffer; `None` when `control` is
/// not a list box.
pub fn list_op(control: Cpp, op: EeUiOp, a: isize, b: isize, c: isize) -> Option<(isize, [f32; 4])> {
    let o = find(Kind::List, control) as *const EeUiList;
    let mut f = buf();
    let r = crate::listobj::list_direct_op(o, op, a, b, c, &mut f)?;
    Some((r, f))
}

/// The class of the list box `control` (`None` for another control).
pub fn list_kind(control: Cpp) -> Option<crate::listobj::EeUiListKind> {
    let o = find(Kind::List, control) as *const EeUiList;
    crate::listobj::list_kind_of(o)
}

/// The list `control`'s line `index` (`GetData(index)` of a `UIListBox<UWideString>`), `None` past the end or for
/// another control.
pub fn list_line(control: Cpp, index: isize) -> Option<Vec<u8>> {
    let (p, _) = list_op(control, EeUiOp::ListLineText, index, 0, 0)?;
    // SAFETY: the line's NUL-terminated bytes (or NULL)
    (p != 0).then(|| unsafe { c_bytes(p as *const c_void) })
}

/// The combo box `control`'s drop-down list (its `UILBString*`), NULL when `control` is not a combo box.
pub fn combo_list(control: Cpp) -> Cpp {
    get_ref::<EeUiCombo>(Kind::Combo, control).map_or(core::ptr::null_mut(), |c| c.list_cpp() as Cpp)
}

/// The graph `control` (a `UIGraph`) handed to `f`; `None` when `control` is not a graph.
pub fn with_graph<R>(control: Cpp, f: impl FnOnce(&EeUiGraph) -> R) -> Option<R> {
    let g = get_ref::<EeUiGraph>(Kind::Graph, control)?;
    Some(f(&g))
}

/// A toolkit control made by its class's constructor over `args` (the controls table's makers, `TblMake`; LLE/UI
/// round 5): the C++ object (its `UIControl*`); NULL in a build without the C++.
pub fn make(args: &crate::tableobj::EeUiTableMake) -> Cpp {
    #[cfg(not(test))]
    {
        let (a, null) = (args as *const crate::tableobj::EeUiTableMake as isize, core::ptr::null_mut());
        crate::lle_hosts::table_make(null, a, 0, 0, 0, &mut []) as Cpp
    }
    #[cfg(test)]
    {
        let _ = args;
        core::ptr::null_mut()
    }
}

/// `delete control` (a `UIControl*` no form holds); nothing in a build without the C++.
pub fn control_delete(control: Cpp) {
    #[cfg(not(test))]
    crate::lle_hosts::makers::control_delete(control);
    #[cfg(test)]
    let _ = control;
}

/// `delete key` (a `UIHotKey*`); nothing in a build without the C++.
pub fn hot_key_delete(key: Cpp) {
    #[cfg(not(test))]
    crate::lle_hosts::makers::hot_key_delete(key);
    #[cfg(test)]
    let _ = key;
}

/// `new UIHotKey` (`UIHotKey*`); NULL in a build without the C++.
pub fn hot_key_new() -> Cpp {
    #[cfg(not(test))]
    return crate::lle_hosts::makers::hot_key_new();
    #[cfg(test)]
    core::ptr::null_mut()
}

// ---- the kind tests (the C++ `dynamic_cast`s of a control the toolkit made; LLE/UI round 5): each answered by the
// control's Rust record, without a lookup check line (a test asks it of controls of every kind)

/// The Rust object of `kind` the C++ object `cpp` has, or NULL (no check line).
fn peek(kind: Kind, cpp: *const c_void) -> *mut c_void {
    if cpp.is_null() {
        return core::ptr::null_mut();
    }
    registry().by_cpp.get(&(cpp as usize, kind)).map_or(core::ptr::null_mut(), |&o| o as *mut c_void)
}

/// The Rust button of `control` when it is a `UIRadioButton` (its record a radio button's), else `None`.
pub fn radio(control: Cpp) -> Option<crate::buttonobj::ButtonRef> {
    peek_ref::<EeUiButton>(Kind::Button, control).filter(|b| b.is_radio())
}

/// `dynamic_cast<UIRadioButton*>(control) != NULL`.
pub fn is_radio(control: Cpp) -> bool {
    radio(control).is_some()
}

/// `dynamic_cast<UIBitmap*>(control) != NULL`: the control type only `UIBitmap`'s constructor gives.
pub fn is_bitmap(control: Cpp) -> bool {
    let r = peek(Kind::Control, control) as *const EeUiControlFields;
    // SAFETY: a live control record
    !r.is_null() && unsafe { (*r).mControlType } == crate::ids::UIControlType::kControlTypeBitmap as c_ulong
}

/// `dynamic_cast<UIListBox<UWideString>*>(control) != NULL`: a list box whose lines are `UWideString`s.
pub fn is_string_list(control: Cpp) -> bool {
    let o = peek(Kind::List, control) as *const EeUiList;
    crate::listobj::list_is_wide(o)
}

/// `dynamic_cast<UIFileComboBox*>(control) != NULL`: the file list record of a combo box.
pub fn is_file_combo(control: Cpp) -> bool {
    peek_ref::<crate::filelistobj::EeUiFileList>(Kind::FileList, control).is_some_and(|l| l.is_combo())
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

// ---- TEST ONLY: the harness's presentation bridge (tools/harness/presentation_bridge.c) finds these by name in the
// map (the manager's and forms' state is Rust's: managerobj.rs, formobj.rs): the UI lock it try-enters, the form
// stack, and a form's id and controls. The toolkit's unit keeps them linked (`/include:`).

/// The manager's UI lock (the one UpdateUI holds).
#[no_mangle]
pub extern "C" fn EETestUILock(manager: *mut c_void) -> *mut c_void {
    manager_call(manager, EeUiManagerCall::UiLock, 0, 0, 0) as *mut c_void
}
/// The number of forms on the manager's stack.
#[no_mangle]
pub extern "C" fn EETestUIFormCount(manager: *mut c_void) -> c_ulong {
    manager_call(manager, EeUiManagerCall::FormCount, 0, 0, 0) as c_ulong
}
/// The stacked form `index`.
#[no_mangle]
pub extern "C" fn EETestUIForm(manager: *mut c_void, index: c_ulong) -> *mut c_void {
    manager_call(manager, EeUiManagerCall::StackedForm, index as isize, 0, 0) as *mut c_void
}
/// The form's id.
#[no_mangle]
pub extern "C" fn EETestUIFormID(form: *mut c_void) -> c_ulong {
    form_call(form, EeUiFormCall::FormId, 0, 0) as c_ulong
}
/// The form's control count.
#[no_mangle]
pub extern "C" fn EETestUIFormControlCount(form: *mut c_void) -> c_ulong {
    form_call(form, EeUiFormCall::ControlCount, 0, 0) as c_ulong
}
/// The form's control `index`.
#[no_mangle]
pub extern "C" fn EETestUIFormControl(form: *mut c_void, index: c_ulong) -> *mut c_void {
    control(form, index)
}
/// `kUIFormManagerPostGame` (lle/UIFormManager.h): the post-game summary's manager, Rust-made (LLE/UI round 12).
pub const FORM_MANAGER_POST_GAME: usize = 1;
/// `new EEPGSFormManager`: the manager's kind word alone (the class had no other member); the form deletes it
/// (lle_chains.rs `form_manager_delete`).
pub fn post_game_manager_new() -> usize {
    Box::into_raw(Box::new(FORM_MANAGER_POST_GAME)) as usize
}

/// Whether the control is exactly the class `name` (`EeUiControlKind::class_name`; the bridge compared vtables
/// before the control family lost them, LLE/UI round 11).
///
/// # Safety
/// `name` a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn EETestUIControlIs(control: *mut c_void, name: *const core::ffi::c_char) -> bool {
    let f = fields(control);
    // SAFETY: a live control's record (found by its C++ pointer); the contract's string
    !f.is_null()
        && unsafe { core::ffi::CStr::from_ptr(name) }.to_bytes() == unsafe { (*f).mControlKind }.class_name().as_bytes()
}

#[cfg(test)]
#[path = "direct_tests.rs"]
mod tests;

/// `combo->ProcessDown()` / `ProcessUp()` (one arrow op: ICF-folded in the original; not virtual since LLE/UI
/// round 10).
#[cfg(not(test))]
pub(crate) fn combo_process_arrow(combo: usize) {
    combo_call(combo as Cpp, EeUiComboCall::ProcessArrow, 0, 0);
}

//! The game's answers to what the WONGUI C++ hosts answered (R6 WON GUI round 46: Button.cpp and WindowManager.cpp's
//! host cases): each a run of the original's statements on the game's live objects, through their Rust objects
//! (registry.rs) and the members Rust lays out (compmem.rs, records.rs). The drivers' worlds keep their own hosts:
//! everything here answers only in the game itself (`is_real_game`).
//!
//! The kind tests that replaced the C++ `dynamic_cast`s on components are here too: a widget's classes are its Rust
//! objects (a scroller's `EeWonScroller`, a shell's `EeWonShell`), a root container is the container its Rust root
//! links.

use crate::compmem::{EeWonCompMembers, EE_WON_COMP_MEMBERS_AT};
use std::ffi::c_void;

use crate::compobj::EeWonComp as K;
use crate::compobj::EeWonCompCall as KC;
use crate::guihost::EeWonGuiOp as Op;
use crate::records::{EE_WON_COMPONENT_SIZE, EE_WON_ROOT_WINDOW_AT};
use crate::registry::{find, EeWonGuiKind as G};

const _: () = assert!(EE_WON_COMP_MEMBERS_AT + std::mem::size_of::<EeWonCompMembers>() == EE_WON_COMPONENT_SIZE);

/// The Rust root of the game's component `c` when it is a root container (its container links it from the root's
/// making to its destruction, the life of a `RootContainer` vtable), else NULL.
pub(crate) fn root_obj(c: isize) -> *const crate::rootobj::EeWonRoot {
    if c == 0 {
        return std::ptr::null();
    }
    let ct = crate::compmem::get(c).ct as *const crate::ctobj::EeWonContainer;
    if ct.is_null() {
        return std::ptr::null();
    }
    // SAFETY: the component's live container
    unsafe { (*ct).root.get() }
}

/// A member of the C++ object `c` at `at` (a pointer-sized one).
///
/// # Safety
/// `c` is a live object with such a member there.
unsafe fn member(c: isize, at: usize) -> isize {
    // SAFETY: the contract
    unsafe { *((c as usize + at) as *const isize) }
}

/// The component host's ops in the game (compobj.rs `EeWonComp`, `b` the receiver).
pub(crate) fn comp_op(k: K, b: isize, c: isize, _d: isize) -> Option<isize> {
    if !crate::compobj::is_real_game() {
        return None;
    }
    Some(match k {
        // `dynamic_cast<RootContainer*>(b)`
        K::AsRoot => {
            if root_obj(b).is_null() {
                0
            } else {
                b
            }
        }
        // `((RootContainer*)b)->mWindow`
        // SAFETY: `b` a live root container (the op's contract)
        K::RootWin => unsafe { member(b, EE_WON_ROOT_WINDOW_AT) },
        // `((RootContainer*)b)->AddBG((BackgroundGrabber*)c)`
        K::RootAddBG => {
            let r = root_obj(b);
            if !r.is_null() {
                // SAFETY: the root's live Rust root
                unsafe { crate::rootobj::ee_won_root_call(r, crate::rootobj::EeWonRootCall::AddBG, c, 0, 0) };
            }
            0
        }
        _ => return None,
    })
}

/// `c`'s Rust object of `kind` as its type.
fn obj<'a, T>(c: isize, kind: G) -> Option<&'a T> {
    // SAFETY: the game's live widget `c` (the ops' contracts); `T` is the type `kind` names
    unsafe { crate::registry::get::<T>(c, kind) }
}

/// The call `k` on the game's component `c` (its dispatch).
fn kc(c: isize, k: KC, a: isize, b: isize, cc: isize) -> isize {
    // SAFETY: the game's live component (the ops' contracts); the call re-enters through Component's entry
    unsafe { crate::compobj::ee_won_comp_call(c as *mut c_void, crate::compobj::host(), k, a, b, cc) }
}

/// A GUIString's text (`s` a `const GUIString*`, NULL for the empty text).
fn text(s: isize) -> Vec<u32> {
    if s == 0 {
        return Vec::new();
    }
    // SAFETY: a live GUIString: its one member, the text's data
    unsafe { crate::guistrobj::data_units(*(s as *const *const c_void)) }
}

/// The GUI hosts' ops in the game (`comp` the asking object's component).
pub(crate) fn gui_op(comp: isize, op: Op, a: isize, b: isize, _c: isize, _d: isize) -> Option<isize> {
    use crate::btnobj::{EeWonBtnCall as B, EeWonButton};
    if !crate::compobj::is_real_game() {
        return None;
    }
    let z = |_: isize| 0;
    Some(match op {
        // ---- the children's calls the controls make (Button.cpp's CtlOp)
        // `a->SetEnabled(b != 0)`
        Op::ChildSetEnabled => z(kc(a, KC::SetEnabled, isize::from(b != 0), 0, 0)),
        // `static_cast<Button*>(a)->Fn2F3440()`: the click
        Op::DlgClick => z(obj::<EeWonButton>(a, G::Button)?.call(B::Click, 0, 0, 0)),
        // `t->Component::HandleComponentEvent(a)` from the control's override: below it
        // SAFETY: the game's live component
        Op::ComponentHandleEvent => z(unsafe { crate::compobj::ee_won_comp_base(comp as *mut c_void, KC::HandleEvent, a, 0, 0) }),
        // `((ScrollArea*)a)->IsRectVisible(*b)` (a viewport whose area was never set: none, not visible)
        Op::VpAreaRectVisible => match obj::<crate::paneobj::EeWonScrollPane>(a, G::Pane) {
            Some(p) => isize::from(p.call(crate::paneobj::EeWonPaneCall::IsRectVisible, b, 0, 0) != 0),
            None => 0,
        },
        // ---- the dialog's (DialogBehavior.cpp's host)
        // `Button::SetDialogDefaultButton(b)` / `UnSetDialogDefaultButton(b)` (the Rust button's statics)
        Op::DlgDefaultButton => {
            use crate::btnobj::EeWonBtnStatic as S;
            z(crate::btnobj::static_call(None, if a != 0 { S::SetDialogDefault } else { S::UnSetDialogDefault }, b))
        }
        // `if (mParent) mParent->BringToTop(this)`
        Op::DlgBringToTop => {
            let p = crate::compmem::get(comp).parent;
            let ct = if p == 0 { 0 } else { crate::compmem::get(p).ct };
            if ct != 0 {
                // SAFETY: the parent's live container
                unsafe { crate::ctobj::ee_won_ct_call(ct as *const _, crate::ctobj::EeWonCtCall::BringToTop, comp, 0, 0) };
            }
            0
        }
        Op::DlgInvalidateRect => z(kc(comp, KC::InvalidateRect, a, 0, 0)),
        // `GetRoot()->EndDialog(a, b)`: the manager's, with the window
        Op::DlgEndDialog => {
            let w = kc(comp, KC::Root, 0, 0, 0);
            z(crate::gamewin::wm3(crate::wmobj::EeWonWmCall::EndDialog, a, w, b)?)
        }
        Op::DlgIsModal => isize::from(crate::gamewin::wm_field(crate::wmobj::EeWonWmField::ModalComponent)? == comp),
        Op::DlgIsDefault => obj::<EeWonButton>(a, G::Button)?.call(B::IsDefaultButton, 0, 0, 0),
        // ---- the WON button's base (`Button::CopyAttributes((Button*)a)`)
        Op::WbBaseCopy => {
            let from = crate::registry::find(a, G::Button) as isize;
            z(obj::<EeWonButton>(comp, G::Button)?.call(B::CopyAttributes, from, 0, 0))
        }
        // ---- the tab control's parts (TabCtrl.cpp's host)
        Op::TabNewContainer => crate::compmade::new_container(),
        Op::TabNewBar => crate::compmade::new_tab_bar(a),
        Op::TabBarOf => crate::compmade::tab_bar_of(a),
        // `mContainerLayout = new LayoutPoint` (held by the member), the point
        Op::TabNewPoint => {
            let p = crate::compmade::new_layout_point();
            let slot = crate::gamefwd::member(comp, |at| at.tab_container_layout)? as *mut isize;
            // SAFETY: the live control's SmartPtr member
            unsafe { crate::gamefwd::set_font(slot, p) };
            p
        }
        // `AddLayoutPoint((LayoutPoint*)a)`
        Op::TabAddLayoutPoint => {
            let ct = crate::compmem::get(comp).ct as *const crate::ctobj::EeWonContainer;
            // SAFETY: the control's live container
            z(unsafe { crate::ctobj::ee_won_ct_layout_call(ct, crate::layoutobj::EeWonLayoutMgrCall::AddLayoutPoint, a, 0, 0) })
        }
        // `static_cast<Button*>(a)->GetText() == *(const GUIString*)b`
        Op::TabTextIs => isize::from(crate::guistring::compare(&text(kc(a, KC::ButtonText, 0, 0, 0)), &text(b)) == 0),
        // ---- the parts the widgets make (GuiHost.cpp's)
        Op::NewComponent => crate::compmade::new_component(),
        Op::NewButton => crate::compmade::new_button(),
        // `dynamic_cast<ScrollbarScroller*>((Scroller*)a)`: every scroller is one (no class derives from Scroller
        // but ScrollbarScroller)
        Op::ScrollerAsBars => {
            if a != 0 && !find(a, G::Scroller).is_null() {
                a
            } else {
                0
            }
        }
        _ => return None,
    })
}

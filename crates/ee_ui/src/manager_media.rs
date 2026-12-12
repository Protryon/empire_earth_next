//! IME composition, candidate window and focus handling on the top form.

use crate::rect::UiRect;

#[cfg(test)]
pub(crate) use ee_audio::sound::menu_music::*;

/// The IME calls on the top form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImeCall {
    /// `AddIMEResultString` (no result).
    AddResult = 0,
    ChangeComposition = 1,
    CloseComposition = 2,
    OpenComposition = 3,
}

/// The manager's IME members as their logic asks about them.
pub trait ImeHost {
    fn lock(&mut self);
    fn unlock(&mut self);
    /// `mFormStack.size() > 0`.
    fn has_form(&self) -> bool;
    /// The call on `mFormStack.back()` -> its result.
    fn form_call(&mut self, call: ImeCall) -> i32;
    /// The top form's keyboard-holding control: whether there is one and it is IME-enabled (`GetIMEEnabled()`, a
    /// virtual), and its rectangle. `current`: through `GetCurrentForm()`, else the stack's back.
    fn captured_ime(&mut self, current: bool) -> bool;
    fn captured_rect(&self, current: bool) -> UiRect;
    /// The window of the manager's screen: whether there is one, its client origin and size.
    fn window(&mut self) -> Option<(f32, f32, u32, u32)>;
    /// `mCandidateWindowOpen`, `mDrawCandidateWindow`.
    fn candidate_open(&self) -> bool;
    fn set_candidate_open(&mut self, v: bool);
    fn set_draw_candidate(&mut self, v: bool);
    /// The candidate window's `SetCandidateList(list, left)`, `OpenCandidateWindow(screen, control)`,
    /// `CloseCandidateWindow()`, `CopyData()`.
    fn candidate_set_list(&mut self, left: f32);
    fn candidate_open_window(&mut self, screen: UiRect, control: UiRect);
    fn candidate_close(&mut self);
    fn candidate_copy(&mut self) -> i32;
}

/// `AddIMEResultString`, `ChangeIMECompositionString`, `CloseIMECompositionString`, `OpenIMECompositionString`: the
/// call on the top form under the UI lock -> its result (`kErrorOK` without a form).
pub(crate) fn ime_form_call(h: &mut impl ImeHost, call: ImeCall) -> i32 {
    let mut result = 0;
    h.lock();
    if h.has_form() {
        result = h.form_call(call);
    }
    h.unlock();
    result
}

/// `ChangeIMECandidateWindow`: for the IME-enabled keyboard control of the current form, a style-2 list of at most
/// one candidate closes the window, any other list opens it at the control's left.
pub(crate) fn change_candidate_window(h: &mut impl ImeHost, style: u32, count: u32) -> i32 {
    h.lock();
    if h.captured_ime(true) {
        if style & 2 != 0 && count <= 1 {
            h.set_candidate_open(false);
        } else {
            h.set_candidate_open(true);
            let left = h.captured_rect(true).left;
            h.candidate_set_list(left);
        }
    }
    h.unlock();
    0
}

/// `OpenIMECandidateWindow`: over the window's client area, for the top form's IME-enabled keyboard control.
pub(crate) fn open_candidate_window(h: &mut impl ImeHost) -> i32 {
    h.lock();
    if h.has_form() && h.captured_ime(false) {
        if let Some((x, y, w, ht)) = h.window() {
            h.set_candidate_open(true);
            let left = x;
            let right = w as f32 + left;
            let top = y;
            let bottom = ht as f32 + top;
            let control = h.captured_rect(false);
            h.candidate_open_window(UiRect::new(left, top, right, bottom), control);
        }
    }
    h.unlock();
    0
}

/// `CloseIMECandidateWindow`.
pub(crate) fn close_candidate_window(h: &mut impl ImeHost) -> i32 {
    h.candidate_close();
    h.set_candidate_open(false);
    0
}

/// `CopyData`'s candidate window: drawn this frame when open -> its copy's result, or `result` unchanged.
pub(crate) fn copy_candidate_window(h: &mut impl ImeHost, result: i32) -> i32 {
    let open = h.candidate_open();
    h.set_draw_candidate(open);
    if open {
        h.candidate_copy()
    } else {
        result
    }
}

#[cfg(test)]
mod tests;

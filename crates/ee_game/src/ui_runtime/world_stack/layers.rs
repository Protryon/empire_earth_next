//! Form stack navigation and visibility. Covered forms close and reopen when uncovered.
//!
//! Faithful to the C++ with one guard: where the original indexed an empty list (`AddClippedForms` with no visible
//! form, `AddToVisibleForms` with a form not on the stack) it read before the vector's start; here those steps are
//! skipped.

use ee_base::plat_ui::rect::UiRect;

/// The manager's lists and the forms' members the stack logic touches.
pub trait StackHost {
    type Form: Clone + Eq;
    /// `mFormStack.size()`.
    fn stack_len(&self) -> usize;
    /// `mFormStack[i]`.
    fn stack(&self, i: usize) -> Self::Form;
    /// `mFormStack.push_back(form)`.
    fn stack_push(&mut self, form: Self::Form);
    /// `mFormStack.pop_back()`.
    fn stack_pop(&mut self);
    /// `mVisibleForms.size()`.
    fn visible_len(&self) -> usize;
    /// `mVisibleForms[i]`.
    fn visible(&self, i: usize) -> Self::Form;
    /// `mVisibleForms.insert(begin() + i, form)`.
    fn visible_insert(&mut self, i: usize, form: Self::Form);
    /// `mVisibleForms.erase(begin() + i)`.
    fn visible_erase(&mut self, i: usize);
    /// `mVisibleForms.push_back(form)`.
    fn visible_push(&mut self, form: Self::Form);
    /// `mVisibleForms.pop_back()`.
    fn visible_pop(&mut self);
    /// `mForms.size()`.
    #[cfg(test)]
    fn forms_len(&self) -> usize;
    /// `mForms[i]`.
    #[cfg(test)]
    fn forms(&self, i: usize) -> Self::Form;
    /// `form->GetRectangle()`.
    fn rect(&self, form: Self::Form) -> UiRect;
    /// `form->GetFormID()`.
    #[cfg(test)]
    fn form_id(&self, form: Self::Form) -> u32;
    /// The virtual `Open()`.
    fn open(&mut self, form: Self::Form, sim_world: &mut ee_sim::World);
    /// The virtual `Close()`.
    fn close(&mut self, form: Self::Form, sim_world: &mut ee_sim::World);
    /// The virtual `Activate()`.
    fn activate(&mut self, form: Self::Form, sim_world: &mut ee_sim::World);
    /// The virtual `Deactivate()`.
    fn deactivate(&mut self, form: Self::Form, sim_world: &mut ee_sim::World);
    /// The virtual `RelayoutForm(rect)`.
    #[cfg(test)]
    fn relayout(&mut self, form: Self::Form, rect: UiRect);
}

/// `GERectangle::Contains(const GERectangle&)`: `inner` inside `outer`, edges included.
fn contains(outer: &UiRect, inner: &UiRect) -> bool {
    inner.left >= outer.left && inner.right <= outer.right && inner.top >= outer.top && inner.bottom <= outer.bottom
}

fn stack_top<H: StackHost>(h: &H) -> Option<H::Form> {
    let n = h.stack_len();
    (n > 0).then(|| h.stack(n - 1))
}

fn on_stack<H: StackHost>(h: &H, form: H::Form) -> bool {
    (0..h.stack_len()).any(|i| h.stack(i) == form)
}

/// `AddClippedForms(index)`: every stacked form below the visible form `index` that only that form covers (no
/// form between them covers it) is made visible again, in stack order.
pub(crate) fn add_clipped_forms<H: StackHost>(h: &mut H, index: usize, sim_world: &mut ee_sim::World) {
    let target = h.visible(index);
    let mut forms = Vec::new();
    let mut i = 0;
    while i < h.stack_len() && h.stack(i) != target {
        let below = h.stack(i);
        if contains(&h.rect(target.clone()), &h.rect(below.clone())) {
            let mut j = i + 1;
            while j < h.stack_len() {
                if h.stack(j) == target {
                    forms.push(below);
                    break;
                }
                if contains(&h.rect(h.stack(j)), &h.rect(below.clone())) {
                    break;
                }
                j += 1;
            }
        }
        i += 1;
    }
    for form in forms {
        add_to_visible_forms(h, form, sim_world);
    }
}

/// `AddToVisibleForms(form)`: a stacked form is inserted into the visible list at its stack position (and opened)
/// unless already there; returns the index. A form not on the stack is not added (the index reached is returned).
pub(crate) fn add_to_visible_forms<H: StackHost>(h: &mut H, form: H::Form, sim_world: &mut ee_sim::World) -> usize {
    let mut index = 0;
    // the C++ compared the empty list's back() here (a read before its start); an empty list never holds the form
    if !(h.visible_len() == 0 && stack_top(h) == Some(form.clone())) {
        let mut i = 0;
        while i < h.stack_len() {
            let visible_here = (index < h.visible_len()).then(|| h.visible(index));
            if h.stack(i) == form {
                if visible_here != Some(form.clone()) {
                    h.visible_insert(index, form.clone());
                    h.open(form.clone(), sim_world);
                }
                return index;
            }
            if Some(h.stack(i)) != visible_here {
                i += 1;
                continue;
            }
            index += 1;
            if index == h.visible_len() {
                break;
            }
            i += 1;
        }
        if i == h.stack_len() {
            return index;
        }
    }
    index = h.visible_len();
    h.visible_push(form.clone());
    h.open(form.clone(), sim_world);
    index
}

/// Close the first covering form above the index and each form it covers below.
pub(crate) fn remove_clipped_forms<H: StackHost>(h: &mut H, index: usize, sim_world: &mut ee_sim::World) {
    let own = h.visible(index);
    let rect = h.rect(own);
    let mut i = index + 1;
    while i < h.visible_len() {
        let above = h.visible(i);
        if contains(&h.rect(above.clone()), &rect) {
            h.close(above.clone(), sim_world);
            h.visible_erase(i);
            break;
        }
        i += 1;
    }
    let mut i = index;
    while i > 0 {
        i -= 1;
        let below = h.visible(i);
        if contains(&rect, &h.rect(below.clone())) {
            h.close(below.clone(), sim_world);
            h.visible_erase(i);
        }
    }
}

/// `Pop`: closes the top form, shows the forms it covered again, dirties its area on the bottom visible form, and
/// activates the form below.
pub fn pop<H: StackHost>(h: &mut H, sim_world: &mut ee_sim::World) {
    if let Some(form) = stack_top(h) {
        h.deactivate(form.clone(), sim_world);
        h.close(form.clone(), sim_world);
        // the C++ indexed the visible list's last slot without checking it has one
        if h.visible_len() > 0 {
            let last = h.visible_len() - 1;
            add_clipped_forms(h, last, sim_world);
        }
        h.stack_pop();
        h.visible_pop();
        if let Some(below) = stack_top(h) {
            h.activate(below.clone(), sim_world);
        }
    }
}

/// `PopTo(form)`: pops until the form is on top, when it is on the stack.
pub(crate) fn pop_to<H: StackHost>(h: &mut H, form: H::Form, sim_world: &mut ee_sim::World) {
    if on_stack(h, form.clone()) {
        while stack_top(h) != Some(form.clone()) {
            pop(h, sim_world);
        }
    }
}

/// `Push(form)`: opens the form on top of the stack (unless it is already stacked), deactivating the old top.
pub fn push<H: StackHost>(h: &mut H, form: H::Form, sim_world: &mut ee_sim::World) {
    if on_stack(h, form.clone()) {
        return;
    }
    if let Some(top) = stack_top(h) {
        h.deactivate(top, sim_world);
    }
    h.stack_push(form.clone());
    h.visible_push(form.clone());
    h.open(form.clone(), sim_world);
    h.activate(form.clone(), sim_world);
    let last = h.visible_len() - 1;
    remove_clipped_forms(h, last, sim_world);
}

/// `SwapForm(form)`: replaces the top form with another (unless already stacked), showing again what the old one
/// covered when the new one does not cover the old top.
pub fn swap_form<H: StackHost>(h: &mut H, form: H::Form, sim_world: &mut ee_sim::World) {
    if on_stack(h, form.clone()) {
        return;
    }
    if let Some(old) = stack_top(h) {
        h.deactivate(old.clone(), sim_world);
        h.close(old.clone(), sim_world);
        h.open(form.clone(), sim_world);
        h.activate(form.clone(), sim_world);
        let last = h.visible_len() - 1;
        let top_visible = h.visible(last);
        if !contains(&h.rect(form.clone()), &h.rect(top_visible)) {
            add_clipped_forms(h, last, sim_world);
        }
        h.stack_pop();
        h.visible_pop();
    } else {
        h.open(form.clone(), sim_world);
        h.activate(form.clone(), sim_world);
    }
    h.stack_push(form.clone());
    h.visible_push(form.clone());
    let last = h.visible_len() - 1;
    remove_clipped_forms(h, last, sim_world);
}

/// Lay out every stacked form using inclusive window bounds.
#[cfg(test)]
pub(crate) fn relayout_all_forms<H: StackHost>(h: &mut H, window_width: u32, window_height: u32) {
    let rect = UiRect::new(0.0, 0.0, window_width as f32 - 1.0, window_height as f32 - 1.0);
    let mut i = 0;
    while i < h.stack_len() {
        let form = h.stack(i);
        h.relayout(form, rect);
        i += 1;
    }
}

/// `GetFormByID`: the first form with the id.
#[cfg(test)]
pub fn form_by_id<H: StackHost>(h: &H, id: u32) -> Option<H::Form> {
    (0..h.forms_len()).map(|i| h.forms(i)).find(|f| h.form_id(f.clone()) == id)
}

#[cfg(test)]
mod tests;

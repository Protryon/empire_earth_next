//! Form layout, lifecycle events and fade state.

use crate::rect::UiRect;

/// `kFadeInRate`.
pub const FADE_IN_RATE: f32 = 1.0 / 700.0;

/// The form events [`LifeHost::process_event`] fires.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormEvent {
    Update = 0,
    Open = 1,
    Close = 2,
}

/// The form, its controls, database records and events as the sequences ask about them.
pub trait LifeHost {
    /// `mLayout.CalculateRectangle(screen, mRectangle, false)`.
    fn layout(&mut self, screen: UiRect);
    /// The window of the manager's screen: `GetWidth()`, `GetHeight()`.
    fn window_size(&self) -> (u32, u32);
    /// `TMGetTime()`.
    fn now(&self) -> u32;
    fn open_time(&self) -> u32;
    fn set_open_time(&mut self, t: u32);
    /// `GetShouldFadeIn()`.
    fn should_fade_in(&mut self) -> bool;
    fn set_fade_opacity(&mut self, v: f32);
    /// The event's `ProcessEvent(this, NULL)` when the form has one -> its result.
    fn process_event(&mut self, which: FormEvent) -> Option<i32>;
    /// `mManager->ProcessAllEventsForForm(this)`.
    fn manager_process_events(&mut self);
}

/// Fire the update event and calculate opacity from the current time.
pub fn copy_data(h: &mut impl LifeHost) -> i32 {
    let mut result = 0;
    if let Some(r) = h.process_event(FormEvent::Update) {
        result = r;
    }
    if h.should_fade_in() {
        let v = h.now().wrapping_sub(h.open_time()) as f32 * FADE_IN_RATE;
        let v = if v < 1.0 { v } else { 1.0 }; // min(v, 1.0f)
        let v = if v > 0.0 { v } else { 0.0 }; // max(.., 0.0f)
        h.set_fade_opacity(v);
    } else {
        h.set_fade_opacity(1.0);
    }
    result
}

/// Lay out the form, fire its open event and record its opening time.
pub fn open(h: &mut impl LifeHost) {
    let (w, ht) = h.window_size();
    let screen = UiRect::new(0.0, 0.0, w as f32 - 1.0, ht as f32 - 1.0);
    h.layout(screen);
    h.process_event(FormEvent::Open);
    let t = h.now();
    h.set_open_time(t);
}

/// Notify the form and flush pending events before the caller tears down the form.
pub fn close(h: &mut impl LifeHost) {
    h.process_event(FormEvent::Close);
    h.manager_process_events();
}

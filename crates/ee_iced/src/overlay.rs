//! The iced screens' runtime over the game's frame: [`Overlay::frame`] once a frame on the graphics thread.
//!
//! A frame draws a stack of screens ([`Layer`]s, bottom first: the HUD, then a dialog over it), as the toolkit draws
//! its visible forms. Each layer is its own iced user interface (its own widget state); only the top one gets the
//! input (the toolkit's top form does), the ones under it are drawn without a cursor.
//!
//! The game's back buffer keeps its pixels from frame to frame (the toolkit redraws only what changed, and draws
//! nothing of a form iced draws), so whatever iced drew last stays until something covers it. Two things make a
//! screen change show only the new screen:
//! - [`Backdrop::Clear`]: a screen that covers the whole frame (a menu) is drawn over a cleared target, so a part it
//!   leaves transparent shows the clear colour, not the screen before it;
//! - [`Overlay::preload`]: iced_wgpu uploads a big picture (2 MiB and more: every 1024 x 768 background) on a worker
//!   thread and draws nothing in its place until the upload is done, which can take several frames; a preloaded
//!   picture is uploaded at once ([`iced_core::image::Renderer::load_image`]) and held while its layer is up.
//!
//! iced_wgpu keeps its pictures in an atlas that grows and never shrinks, and keeps the buffers it uploaded them
//! through. So once enough uploaded pictures are gone ([`STALE_BYTES`]) the renderer is made anew on the same
//! engine: the pipelines and the glyphs stay, the pictures still shown are uploaded again.

mod preedit;

use iced_core::image::Renderer as _;
use iced_core::{mouse, Color, Event, Point, Size, Theme};
use iced_runtime::user_interface::{self, UserInterface};

use crate::probe::{FocusProbe, Probe, Probed};
use crate::{Element, Renderer};

/// What a frame draws into (see `ee_render::renderer::system::OverlayTarget`).
pub struct Target<'a> {
    pub adapter: &'a wgpu::Adapter,
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub view: &'a wgpu::TextureView,
    pub format: wgpu::TextureFormat,
    /// texels
    pub physical: (u32, u32),
    /// the game's pixels: the screen's layout size and the cursor's space
    pub logical: (u32, u32),
}

impl Target<'_> {
    /// The physical pixels per logical one. The display computes `render_scale` from the height
    /// (`modes::render_scale(mode_height)`), so `physical.1 / logical.1` is the exact factor (`physical.0` can be
    /// truncated by < 1 px when `logical.0 * scale` is not whole, e.g. 1024 * 4/3 = 1365.33 -> 1365).
    pub fn scale(&self) -> f32 {
        if self.logical.1 > 0 {
            self.physical.1 as f32 / self.logical.1 as f32
        } else if self.logical.0 > 0 {
            self.physical.0 as f32 / self.logical.0 as f32
        } else {
            1.0
        }
    }
}

/// What is under the bottom layer when it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Backdrop {
    /// The game's frame (an in-game dialog or the HUD over the world).
    Keep,
    /// A colour: the screen covers the frame (a menu), and nothing drawn before it may show through.
    Clear(Color),
}

impl Backdrop {
    /// The clear colour of the frame's render pass (`None`: load what is there).
    pub fn clear_color(self) -> Option<Color> {
        match self {
            Backdrop::Keep => None,
            Backdrop::Clear(color) => Some(color),
        }
    }
}

/// One screen of a frame's stack: `key` names it from frame to frame (its widget state and held pictures). The key is
/// the caller's: any value that tells its screens apart (the game's screen ids).
pub struct Layer<'a, M, R = Renderer, K = u32> {
    pub key: K,
    /// Widget to focus before processing input on the first frame of a new top layer.
    pub initial_focus: Option<&'static str>,
    pub element: Element<'a, M, R>,
}

/// The preloaded pictures' bytes that may be gone before the renderer is made anew: one 4x background (48 MB) is over
/// it, the original textures' backgrounds (3 MB each) seldom are.
const STALE_BYTES: u64 = 16 << 20;

struct Gpu {
    device: wgpu::Device,
    format: wgpu::TextureFormat,
    engine: iced_wgpu::Engine,
    renderer: Renderer,
    /// the bytes of the preloaded pictures `renderer` has uploaded, held or not
    uploaded: u64,
}

/// A decoded picture's bytes on the device.
fn picture_bytes(allocation: &iced_core::image::Allocation) -> u64 {
    let size = allocation.size();
    4 * u64::from(size.width) * u64::from(size.height)
}

/// The renderer-independent part of the runtime: each layer's widget tree cache, the events queued for the top
/// layer since the last frame, and what the last frame found of the top layer. [`Overlay`] runs it on iced_wgpu's
/// renderer; the tests on iced_tiny_skia's.
pub struct Session<K = u32> {
    caches: Vec<(K, user_interface::Cache)>,
    /// events since the last frame, each with the cursor to apply it at (`None`: the pointer's)
    events: Vec<(Event, Option<Point>)>,
    last_cursor: Option<Point>,
    probed: Vec<Probed>,
    text_focused: bool,
    composing: Option<K>,
    focusable_bounds: Vec<iced_core::Rectangle>,
    /// The last frame had a top layer that got no input, sent nothing and asked for no redraw: made again from the same
    /// screen at the same pointer, it would come out the same.
    settled: bool,
}

impl<K> Default for Session<K> {
    fn default() -> Self {
        Session {
            caches: Vec::new(),
            events: Vec::new(),
            last_cursor: None,
            probed: Vec::new(),
            text_focused: false,
            composing: None,
            focusable_bounds: Vec::new(),
            settled: false,
        }
    }
}

impl<K: Copy + PartialEq> Session<K> {
    /// Queues a platform event for the top layer's next frame, at the pointer.
    pub fn push(&mut self, event: Event) {
        self.events.push((event, None));
    }

    /// Queues events at `cursor` (the fixture's synthetic clicks), not at the pointer.
    pub fn push_at(&mut self, events: impl IntoIterator<Item = Event>, cursor: Point) {
        self.events.extend(events.into_iter().map(|e| (e, Some(cursor))));
    }

    /// The top layer's probed widgets of the last frame (the fixture's listing).
    pub fn probed(&self) -> &[Probed] {
        &self.probed
    }

    /// Whether a widget of the top layer held the keyboard focus (a text input) after the last frame.
    pub fn text_focused(&self) -> bool {
        self.text_focused
    }

    /// Logical bounds of focusable widgets (text inputs) on the top layer from the last frame.
    pub fn focusable_bounds(&self) -> &[iced_core::Rectangle] {
        &self.focusable_bounds
    }

    /// Forgets layer `key`'s widget state (a screen that opens again starts fresh).
    pub fn reset_layer(&mut self, key: K) {
        if self.composing == Some(key) {
            self.composing = None;
        }
        self.caches.retain(|(k, _)| *k != key);
        self.settled = false;
    }

    /// Whether the last frame's drawing stands for this one too, if the screen itself has not changed: it had settled,
    /// and neither input nor the pointer's place is new since.
    pub fn stands(&self, pointer: Point) -> bool {
        self.caches.len() == 1 && self.static_layers_stand(pointer)
    }

    /// As with stands, for a stack whose lower layers are frozen behind the top dialog.
    pub fn static_layers_stand(&self, pointer: Point) -> bool {
        self.settled && self.events.is_empty() && self.last_cursor == Some(pointer)
    }

    /// Forgets everything (every layer's widget state, the queued events, the last frame's findings).
    pub fn reset(&mut self) {
        self.caches.clear();
        self.composing = None;
        self.events.clear();
        self.last_cursor = None;
        self.probed.clear();
        self.text_focused = false;
        self.focusable_bounds.clear();
        self.settled = false;
    }

    /// One frame on `renderer`: each layer (laid out at `logical`), bottom first, is built from its cache and drawn
    /// into the renderer, then handed to `present` (its index); the top layer first gets the queued events, at
    /// `pointer` (its copy and paste through `clipboard`), and is probed. Layers not in the frame lose their widget
    /// state. Returns the top layer's messages.
    pub fn run<'a, M, R: crate::UiRenderer>(
        &mut self,
        renderer: &mut R,
        logical: Size,
        pointer: Point,
        layers: Vec<Layer<'a, M, R, K>>,
        clipboard: &mut dyn iced_core::Clipboard,
        mut present: impl FnMut(&mut R, usize),
    ) -> Vec<M> {
        let mut events = std::mem::take(&mut self.events);
        if self.last_cursor != Some(pointer) {
            events.insert(0, (Event::Mouse(mouse::Event::CursorMoved { position: pointer }), None));
        }
        let top_key = layers.last().map(|layer| layer.key);
        if self.composing != top_key {
            self.composing = None;
        }
        for (event, _) in &events {
            match event {
                Event::InputMethod(iced_core::input_method::Event::Preedit(content, _)) => {
                    self.composing = top_key.filter(|_| !content.is_empty());
                }
                Event::InputMethod(_) | Event::Window(iced_core::window::Event::Unfocused) => self.composing = None,
                _ => {}
            }
        }
        let top = layers.len().checked_sub(1);
        self.settled = !layers.is_empty() && events.is_empty() && self.composing.is_none();
        let mut caches = Vec::with_capacity(layers.len());
        let mut messages = Vec::new();
        self.probed.clear();
        self.text_focused = false;
        self.focusable_bounds.clear();
        for (index, layer) in layers.into_iter().enumerate() {
            let cache = self.caches.iter().position(|(k, _)| *k == layer.key).map(|at| self.caches.swap_remove(at).1);
            let new_layer = cache.is_none();
            let mut ui = UserInterface::build(layer.element, logical, cache.unwrap_or_default(), renderer);
            let (cursor, composition) = if Some(index) == top {
                if let Some(id) = layer.initial_focus.filter(|_| new_layer) {
                    ui.operate(renderer, &mut iced_core::widget::operation::focusable::focus::<()>(id.into()));
                }
                // runs of events at the same cursor (a synthetic click is at its own)
                let mut start = 0;
                while start < events.len() {
                    let at = events[start].1;
                    let end = events[start..].iter().position(|e| e.1 != at).map_or(events.len(), |n| start + n);
                    let run: Vec<Event> = events[start..end].iter().map(|e| e.0.clone()).collect();
                    // Cache the position the widgets actually received. A synthetic click can
                    // temporarily move hover away from an otherwise stationary game pointer.
                    let position = at.unwrap_or(pointer);
                    self.last_cursor = Some(position);
                    let cursor = mouse::Cursor::Available(position);
                    ui.update(&run, cursor, renderer, clipboard, &mut messages);
                    start = end;
                }
                // iced 0.14 buttons set their visual status only on RedrawRequested. The view is
                // rebuilt every frame, even when the mouse is still. Keep a synthetic click at its
                // own position until the next frame restores the game pointer.
                let cursor = mouse::Cursor::Available(self.last_cursor.unwrap_or(pointer));
                let redraw = Event::Window(iced_core::window::Event::RedrawRequested(iced_core::time::Instant::now()));
                let (state, _) = ui.update(&[redraw], cursor, renderer, clipboard, &mut messages);
                self.settled &= messages.is_empty()
                    && matches!(
                        state,
                        user_interface::State::Updated { redraw_request: iced_core::window::RedrawRequest::Wait, .. }
                    );
                let mut probe = Probe::default();
                ui.operate(renderer, &mut probe);
                self.probed = probe.found;
                let mut focus = FocusProbe::default();
                ui.operate(renderer, &mut focus);
                self.text_focused = focus.focused;
                self.focusable_bounds = focus.focusable_bounds;
                // TextInput reports its pending composition and caret on the same redraw.
                (cursor, self.composing.is_some().then_some(state))
            } else {
                // under the top layer: no input, no hover
                (mouse::Cursor::Unavailable, None)
            };
            let style = iced_core::renderer::Style { text_color: Color::WHITE };
            ui.draw(renderer, &Theme::Dark, &style, cursor);
            if let Some(user_interface::State::Updated { input_method, .. }) = composition {
                preedit::draw(renderer, logical, input_method);
            }
            caches.push((layer.key, ui.into_cache()));
            present(renderer, index);
        }
        self.caches = caches;
        messages
    }
}

/// What a frame was drawn from, but for the pointer and the input (the [`Session`] knows them).
#[derive(Clone, Copy, PartialEq)]
struct Shown {
    revision: u64,
    physical: (u32, u32),
    logical: (u32, u32),
    backdrop: Backdrop,
}

/// The screens' runtime on the game's GPU. `M` is their message.
pub struct Overlay<M, K = u32> {
    gpu: Option<Gpu>,
    session: Session<K>,
    /// what the renderer still holds the drawing of (`None`: of a frame that named no revision)
    shown: Option<Shown>,
    /// pictures to upload before the next frame draws ([`Overlay::preload`]), by layer
    preload: Vec<(K, iced_core::image::Handle)>,
    /// the uploaded pictures, held while their layer is up (kept with their handle so a recreated GPU re-uploads them)
    held: Vec<(K, iced_core::image::Handle, iced_core::image::Allocation)>,
    default_font: iced_core::Font,
    default_text_size: f32,
    _message: std::marker::PhantomData<fn() -> M>,
}

impl<M, K: Copy + PartialEq> Overlay<M, K> {
    pub fn new(default_font: iced_core::Font, default_text_size: f32) -> Self {
        Overlay {
            gpu: None,
            session: Session::default(),
            shown: None,
            preload: Vec::new(),
            held: Vec::new(),
            default_font,
            default_text_size,
            _message: std::marker::PhantomData,
        }
    }

    /// Queues a platform event for the top layer's next frame, at the pointer.
    pub fn push(&mut self, event: Event) {
        self.session.push(event);
    }

    /// Queues events at `cursor` (the fixture's synthetic clicks), not at the pointer.
    pub fn push_at(&mut self, events: impl IntoIterator<Item = Event>, cursor: Point) {
        self.session.push_at(events, cursor);
    }

    /// The top layer's probed widgets of the last frame (the fixture's listing).
    pub fn probed(&self) -> &[Probed] {
        self.session.probed()
    }

    /// Whether a widget of the top layer held the keyboard focus after the last frame.
    pub fn text_focused(&self) -> bool {
        self.session.text_focused()
    }

    /// Logical bounds of focusable widgets (text inputs) on the top layer from the last frame.
    pub fn focusable_bounds(&self) -> &[iced_core::Rectangle] {
        self.session.focusable_bounds()
    }

    /// Forgets layer `key`'s widget state and pictures (a screen that opens again starts fresh).
    pub fn reset_layer(&mut self, key: K) {
        self.session.reset_layer(key);
        self.preload.retain(|(k, _)| *k != key);
        self.held.retain(|(k, _, _)| *k != key);
    }

    /// Forgets every layer's widget state and pictures, and the queued events.
    pub fn reset(&mut self) {
        self.session.reset();
        self.preload.clear();
        self.held.clear();
    }

    /// Pictures the next frame uploads before it draws, held while layer `key` is up: a screen's big pictures, so
    /// that its first frame is whole.
    pub fn preload(&mut self, key: K, handles: impl IntoIterator<Item = iced_core::image::Handle>) {
        self.preload.extend(handles.into_iter().map(|h| (key, h)));
    }

    /// Synchronizes layer `key`'s preloaded/held pictures to `handles`: drops stale pictures no longer in `handles`
    /// and queues any newly-added handle (e.g. a dynamic backdrop change) for synchronous upload before the next
    /// frame draws, doing no GPU work when the layer's handles are unchanged.
    pub fn sync_preload(&mut self, key: K, handles: impl IntoIterator<Item = iced_core::image::Handle>) {
        let desired: Vec<iced_core::image::Handle> = handles.into_iter().collect();
        self.held.retain(|(k, h, _)| *k != key || desired.iter().any(|d| d.id() == h.id()));
        self.preload.retain(|(k, h)| *k != key || desired.iter().any(|d| d.id() == h.id()));
        for handle in desired {
            let id = handle.id();
            let already_pending = self.preload.iter().any(|(k, h)| *k == key && h.id() == id);
            let already_held = self.held.iter().any(|(k, h, _)| *k == key && h.id() == id);
            if !already_pending && !already_held {
                self.preload.push((key, handle));
            }
        }
    }

    /// Pictures waiting for the next frame's upload, with their layers.
    pub fn pending_preloads(&self) -> &[(K, iced_core::image::Handle)] {
        &self.preload
    }

    fn renderer(&self, engine: &iced_wgpu::Engine) -> Renderer {
        Renderer::new(engine.clone(), self.default_font, iced_core::Pixels(self.default_text_size))
    }

    /// Allocations are invalid on another renderer: re-queues their handles, so that its first frame uploads them
    /// synchronously before drawing.
    fn upload_held_again(&mut self) {
        for (key, handle, _) in std::mem::take(&mut self.held) {
            let id = handle.id();
            if !self.preload.iter().any(|(k, h)| *k == key && h.id() == id) {
                self.preload.push((key, handle));
            }
        }
    }

    /// One frame: the layers (made by `layers` for the target's logical size, bottom first) are drawn into the target,
    /// the bottom one over `backdrop`; the top one gets the queued events, at `pointer` (the game's pointer in its
    /// pixels; copy and paste through `clipboard`). Returns the top layer's messages.
    ///
    /// `revision` is the caller's word for the state of its only layer: a number that is another one whenever `layers`
    /// would make another element (`None`: it changes by itself, or there are more layers). While it, the target's
    /// sizes, the backdrop and the pointer stay as they were and no input came, `layers` is not asked: the renderer
    /// draws what it holds of the last frame once more. A layer that opens again ([`Overlay::reset_layer`]) is always
    /// made anew, so a screen may count its revisions from zero.
    pub fn frame<'a>(
        &mut self,
        target: &Target<'_>,
        pointer: Point,
        backdrop: Backdrop,
        revision: Option<u64>,
        clipboard: &mut dyn iced_core::Clipboard,
        layers: impl FnOnce(Size) -> Vec<Layer<'a, M, Renderer, K>>,
    ) -> Vec<M> {
        if self.gpu.as_ref().is_none_or(|g| g.device != *target.device || g.format != target.format) {
            let engine = iced_wgpu::Engine::new(
                target.adapter,
                target.device.clone(),
                target.queue.clone(),
                target.format,
                None,
                iced_graphics::Shell::headless(),
            );
            let renderer = self.renderer(&engine);
            self.gpu =
                Some(Gpu { device: target.device.clone(), format: target.format, engine, renderer, uploaded: 0 });
            self.session.caches.clear();
            self.shown = None;
            self.upload_held_again();
        }
        let viewport = iced_graphics::Viewport::with_physical_size(
            Size::new(target.physical.0, target.physical.1),
            target.scale(),
        );
        let shown =
            revision.map(|revision| Shown { revision, physical: target.physical, logical: target.logical, backdrop });
        if shown.is_some() && shown == self.shown && self.preload.is_empty() && self.session.stands(pointer) {
            let gpu = self.gpu.as_mut().expect("made above");
            gpu.renderer.present(backdrop.clear_color(), target.format, target.view, &viewport);
            return Vec::new();
        }
        self.shown = shown;
        let logical = Size::new(target.logical.0 as f32, target.logical.1 as f32);
        let layers = layers(logical);
        self.held.retain(|(k, _, _)| layers.iter().any(|l| l.key == *k));
        // Before the new pictures' upload, so that the closed screen's and the opened one's are not both on the device.
        let held: u64 = self.held.iter().map(|(_, _, allocation)| picture_bytes(allocation)).sum();
        if self.gpu.as_ref().is_some_and(|g| g.uploaded.saturating_sub(held) >= STALE_BYTES) {
            self.upload_held_again();
            let engine = self.gpu.as_ref().expect("made above").engine.clone();
            let renderer = self.renderer(&engine);
            let gpu = self.gpu.as_mut().expect("made above");
            gpu.renderer = renderer;
            gpu.uploaded = 0;
        }
        let gpu = self.gpu.as_mut().expect("made above");
        for (key, handle) in std::mem::take(&mut self.preload) {
            // a picture that does not load draws nothing, as it would have
            if let Ok(allocation) = gpu.renderer.load_image(&handle) {
                gpu.uploaded += picture_bytes(&allocation);
                self.held.push((key, handle, allocation));
            }
        }
        // a picture of a layer that is not up is not held
        self.held.retain(|(k, _, _)| layers.iter().any(|l| l.key == *k));
        self.session.run(&mut gpu.renderer, logical, pointer, layers, clipboard, |renderer, index| {
            // the bottom layer over the backdrop, each later one over what is drawn
            let clear = if index == 0 { backdrop.clear_color() } else { None };
            renderer.present(clear, target.format, target.view, &viewport);
        })
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod preload_tests {
    use super::*;

    #[test]
    fn sync_preload_deduplicates_and_replaces_changed_backdrop() {
        let mut overlay = Overlay::<()>::new(iced_core::Font::DEFAULT, 16.0);
        let bg_a = crate::Rgba { width: 2, height: 2, pixels: vec![10; 16], scale: 1 }.handle();
        let bg_b = crate::Rgba { width: 2, height: 2, pixels: vec![200; 16], scale: 1 }.handle();
        let other = crate::Rgba { width: 2, height: 2, pixels: vec![99; 16], scale: 1 }.handle();

        // Duplicate handles for the same layer are collapsed to a single pending upload.
        overlay.sync_preload(11, [bg_a.clone(), bg_a.clone()]);
        overlay.sync_preload(28, [other.clone()]);
        assert_eq!(overlay.pending_preloads().len(), 2);

        // Switching layer 11's backdrop drops bg_a and queues bg_b without touching layer 28.
        overlay.sync_preload(11, [bg_b.clone()]);
        let pending: Vec<(u32, iced_core::image::Id)> =
            overlay.pending_preloads().iter().map(|(k, h)| (*k, h.id())).collect();
        assert_eq!(pending, vec![(28, other.id()), (11, bg_b.id())]);

        // Clearing layer 11's handles leaves layer 28 intact.
        overlay.sync_preload(11, []);
        let pending_after: Vec<(u32, iced_core::image::Id)> =
            overlay.pending_preloads().iter().map(|(k, h)| (*k, h.id())).collect();
        assert_eq!(pending_after, vec![(28, other.id())]);
    }
}

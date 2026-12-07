//! One iced screen's runtime over the game's frame: [`Overlay::frame`] once a frame on the graphics thread.
//!
//! The game's back buffer keeps its pixels from frame to frame (the toolkit redraws only what changed, and draws
//! nothing of a form iced draws), so whatever iced drew last stays until something covers it. Two things make a
//! screen change show only the new screen:
//! - [`Backdrop::Clear`]: a screen that covers the whole frame (a menu) is drawn over a cleared target, so a part it
//!   leaves transparent shows the clear colour, not the screen before it;
//! - [`Overlay::preload`]: iced_wgpu uploads a big picture (2 MiB and more: every 1024 x 768 background) on a worker
//!   thread and draws nothing in its place until the upload is done, which can take several frames; a preloaded
//!   picture is uploaded at once ([`iced_core::image::Renderer::load_image`]) and held while its screen is up.

use iced_core::image::Renderer as _;
use iced_core::{mouse, Color, Event, Point, Size, Theme};
use iced_runtime::user_interface::{self, UserInterface};

use crate::probe::{Probe, Probed};
use crate::{Element, Renderer};

/// What a frame draws into (GX's back buffer; see `ee_render::gx::gx::OverlayTarget`).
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

/// What is under a screen when it is drawn.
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

struct Gpu {
    device: wgpu::Device,
    format: wgpu::TextureFormat,
    renderer: Renderer,
}

/// The renderer-independent part of a screen's runtime: its widget tree's cache, the events queued since the last
/// frame and what the last frame found. [`Overlay`] runs it on iced_wgpu's renderer; the tests on iced_tiny_skia's.
#[derive(Default)]
pub struct Session {
    cache: Option<user_interface::Cache>,
    /// events since the last frame, each with the cursor to apply it at (`None`: the pointer's)
    events: Vec<(Event, Option<Point>)>,
    last_cursor: Option<Point>,
    probed: Vec<Probed>,
}

impl Session {
    /// Queues a platform event for the next frame, at the pointer.
    pub fn push(&mut self, event: Event) {
        self.events.push((event, None));
    }

    /// Queues events at `cursor` (the fixture's synthetic clicks), not at the pointer.
    pub fn push_at(&mut self, events: impl IntoIterator<Item = Event>, cursor: Point) {
        self.events.extend(events.into_iter().map(|e| (e, Some(cursor))));
    }

    /// The probed widgets of the last frame (the fixture's listing).
    pub fn probed(&self) -> &[Probed] {
        &self.probed
    }

    /// Forgets the widget tree's state (a screen that closes and opens again starts fresh).
    pub fn reset(&mut self) {
        self.cache = None;
        self.events.clear();
        self.last_cursor = None;
        self.probed.clear();
    }

    /// One frame on `renderer`: the screen (`view`, laid out at `logical`) gets the queued events, at `pointer`, is
    /// probed and drawn (into the renderer's layers: the caller presents them). Returns the screen's messages.
    pub fn run<'a, M, R: crate::UiRenderer>(
        &mut self,
        renderer: &mut R,
        logical: Size,
        pointer: Point,
        view: impl FnOnce(Size) -> Element<'a, M, R>,
    ) -> Vec<M> {
        let mut events = std::mem::take(&mut self.events);
        if self.last_cursor != Some(pointer) {
            events.insert(0, (Event::Mouse(mouse::Event::CursorMoved { position: pointer }), None));
            self.last_cursor = Some(pointer);
        }

        let cache = self.cache.take().unwrap_or_default();
        let mut ui = UserInterface::build(view(logical), logical, cache, renderer);
        let mut messages = Vec::new();
        let mut clipboard = iced_core::clipboard::Null;
        // runs of events at the same cursor (a synthetic click is at its own)
        let mut start = 0;
        while start < events.len() {
            let at = events[start].1;
            let end = events[start..].iter().position(|e| e.1 != at).map_or(events.len(), |n| start + n);
            let run: Vec<Event> = events[start..end].iter().map(|e| e.0.clone()).collect();
            let cursor = mouse::Cursor::Available(at.unwrap_or(pointer));
            ui.update(&run, cursor, renderer, &mut clipboard, &mut messages);
            start = end;
        }
        let mut probe = Probe::default();
        ui.operate(renderer, &mut probe);
        self.probed = probe.found;
        let style = iced_core::renderer::Style { text_color: Color::WHITE };
        ui.draw(renderer, &Theme::Dark, &style, mouse::Cursor::Available(pointer));
        self.cache = Some(ui.into_cache());
        messages
    }
}

/// A screen's runtime on the game's GPU. `M` is its message.
pub struct Overlay<M> {
    gpu: Option<Gpu>,
    session: Session,
    /// pictures to upload before the next frame draws ([`Overlay::preload`])
    preload: Vec<iced_core::image::Handle>,
    /// the uploaded pictures, held while the screen is up
    held: Vec<iced_core::image::Allocation>,
    default_font: iced_core::Font,
    default_text_size: f32,
    _message: std::marker::PhantomData<fn() -> M>,
}

impl<M> Overlay<M> {
    pub fn new(default_font: iced_core::Font, default_text_size: f32) -> Self {
        Overlay {
            gpu: None,
            session: Session::default(),
            preload: Vec::new(),
            held: Vec::new(),
            default_font,
            default_text_size,
            _message: std::marker::PhantomData,
        }
    }

    /// Queues a platform event for the next frame, at the pointer.
    pub fn push(&mut self, event: Event) {
        self.session.push(event);
    }

    /// Queues events at `cursor` (the fixture's synthetic clicks), not at the pointer.
    pub fn push_at(&mut self, events: impl IntoIterator<Item = Event>, cursor: Point) {
        self.session.push_at(events, cursor);
    }

    /// The probed widgets of the last frame (the fixture's listing).
    pub fn probed(&self) -> &[Probed] {
        self.session.probed()
    }

    /// Forgets the widget tree's state and the held pictures (a screen that closes and opens again starts fresh).
    pub fn reset(&mut self) {
        self.session.reset();
        self.preload.clear();
        self.held.clear();
    }

    /// Pictures the next frame uploads before it draws (and holds until [`Overlay::reset`]): a screen's big pictures,
    /// so that its first frame is whole.
    pub fn preload(&mut self, handles: impl IntoIterator<Item = iced_core::image::Handle>) {
        self.preload.extend(handles);
    }

    /// Pictures waiting for the next frame's upload.
    pub fn pending_preloads(&self) -> &[iced_core::image::Handle] {
        &self.preload
    }

    /// One frame: the screen (`view`, laid out at the target's logical size) gets the queued events, at `pointer`
    /// (the game's pointer in its pixels), and is drawn into the target over `backdrop`. Returns the screen's
    /// messages.
    pub fn frame<'a>(
        &mut self,
        target: &Target<'_>,
        pointer: Point,
        backdrop: Backdrop,
        view: impl FnOnce(Size) -> Element<'a, M>,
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
            let renderer = Renderer::new(engine, self.default_font, iced_core::Pixels(self.default_text_size));
            self.gpu = Some(Gpu { device: target.device.clone(), format: target.format, renderer });
            self.session.cache = None;
        }
        let gpu = self.gpu.as_mut().expect("made above");
        for handle in std::mem::take(&mut self.preload) {
            // a picture that does not load draws nothing, as it would have
            if let Ok(allocation) = gpu.renderer.load_image(&handle) {
                self.held.push(allocation);
            }
        }
        let logical = Size::new(target.logical.0 as f32, target.logical.1 as f32);
        let scale = if target.logical.0 > 0 { target.physical.0 as f32 / target.logical.0 as f32 } else { 1.0 };
        let messages = self.session.run(&mut gpu.renderer, logical, pointer, view);
        let viewport =
            iced_graphics::Viewport::with_physical_size(Size::new(target.physical.0, target.physical.1), scale);
        gpu.renderer.present(backdrop.clear_color(), target.format, target.view, &viewport);
        messages
    }
}

#[cfg(test)]
mod tests;

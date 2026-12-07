//! The overlay's frame on iced's CPU renderer over a back buffer that keeps its pixels between frames, as the game's
//! does: a screen change shows only the new screen when it is drawn over [`Backdrop::Clear`].

use super::*;
use iced_core::{Length, Rectangle};
use iced_widget::container;

type Cpu = iced_tiny_skia::Renderer;

const W: u32 = 64;
const H: u32 = 48;

/// The game's back buffer: kept between frames; each present composites the frame's drawing over it (or over the
/// clear colour), as `Renderer::present` does with a load or a clear pass.
struct BackBuffer(tiny_skia::Pixmap);

impl BackBuffer {
    fn new() -> Self {
        BackBuffer(tiny_skia::Pixmap::new(W, H).expect("pixmap"))
    }

    fn present(&mut self, renderer: &mut Cpu, backdrop: Backdrop) {
        let mut drawn = tiny_skia::Pixmap::new(W, H).expect("pixmap");
        let mut mask = tiny_skia::Mask::new(W, H).expect("mask");
        let viewport = iced_graphics::Viewport::with_physical_size(Size::new(W, H), 1.0);
        let all = Rectangle::with_size(Size::new(W as f32, H as f32));
        renderer.draw(&mut drawn.as_mut(), &mut mask, &viewport, &[all], Color::TRANSPARENT);
        if let Some(c) = backdrop.clear_color() {
            self.0.fill(tiny_skia::Color::from_rgba(c.b, c.g, c.r, c.a).expect("colour"));
        }
        self.0.draw_pixmap(
            0,
            0,
            drawn.as_ref(),
            &tiny_skia::PixmapPaint::default(),
            tiny_skia::Transform::identity(),
            None,
        );
    }

    fn rgb(&self, x: u32, y: u32) -> (u8, u8, u8) {
        // iced_tiny_skia draws BGRA
        let p = self.0.pixel(x, y).expect("in the buffer").demultiply();
        (p.blue(), p.green(), p.red())
    }
}

/// A menu that paints the whole frame red.
fn full_red<'a>(_: Size) -> Element<'a, (), Cpu> {
    container(iced_widget::Space::new())
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_| container::Style { background: Some(Color::from_rgb8(255, 0, 0).into()), ..Default::default() })
        .into()
}

/// A screen that paints only a 16 x 16 green square in its top-left corner (the rest transparent, as a screen whose
/// background is not uploaded yet).
fn green_corner<'a>(_: Size) -> Element<'a, (), Cpu> {
    container(
        container(iced_widget::Space::new())
            .width(16)
            .height(16)
            .style(|_| container::Style { background: Some(Color::from_rgb8(0, 255, 0).into()), ..Default::default() }),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn frame(
    buffer: &mut BackBuffer,
    session: &mut Session,
    backdrop: Backdrop,
    view: impl FnOnce(Size) -> Element<'static, (), Cpu>,
) {
    let mut renderer = Cpu::new(iced_core::Font::DEFAULT, iced_core::Pixels(16.0));
    session.run(&mut renderer, Size::new(W as f32, H as f32), Point::new(1.0, 1.0), view);
    buffer.present(&mut renderer, backdrop);
}

#[test]
fn a_screen_change_over_a_clear_backdrop_shows_only_the_new_screen() {
    let mut buffer = BackBuffer::new();
    let mut session = Session::default();
    frame(&mut buffer, &mut session, Backdrop::Clear(Color::BLACK), full_red);
    assert_eq!(buffer.rgb(40, 40), (255, 0, 0));

    session.reset();
    frame(&mut buffer, &mut session, Backdrop::Clear(Color::BLACK), green_corner);
    assert_eq!(buffer.rgb(5, 5), (0, 255, 0), "the new screen draws");
    assert_eq!(buffer.rgb(40, 40), (0, 0, 0), "nothing of the old screen is left");
}

#[test]
fn a_kept_backdrop_shows_what_was_there() {
    // what the game had before: an in-game screen keeps the world under it (and a menu used to keep the last menu)
    let mut buffer = BackBuffer::new();
    let mut session = Session::default();
    frame(&mut buffer, &mut session, Backdrop::Keep, full_red);
    session.reset();
    frame(&mut buffer, &mut session, Backdrop::Keep, green_corner);
    assert_eq!(buffer.rgb(5, 5), (0, 255, 0));
    assert_eq!(buffer.rgb(40, 40), (255, 0, 0));
}

#[test]
fn backdrops_give_the_render_pass_its_clear() {
    assert_eq!(Backdrop::Keep.clear_color(), None);
    assert_eq!(Backdrop::Clear(Color::BLACK).clear_color(), Some(Color::BLACK));
}

#[test]
fn preloads_wait_for_the_next_frame_and_a_reset_drops_them() {
    let mut overlay = Overlay::<()>::new(iced_core::Font::DEFAULT, 16.0);
    let picture = crate::Rgba { width: 2, height: 2, pixels: vec![255; 16] }.handle();
    overlay.preload([picture.clone(), picture]);
    assert_eq!(overlay.pending_preloads().len(), 2);
    overlay.reset();
    assert!(overlay.pending_preloads().is_empty());
}

#[test]
fn a_session_reset_forgets_queued_events_and_probes() {
    let mut session = Session::default();
    session.push(Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)));
    session.reset();
    let mut renderer = Cpu::new(iced_core::Font::DEFAULT, iced_core::Pixels(16.0));
    let messages: Vec<()> = session.run(&mut renderer, Size::new(10.0, 10.0), Point::ORIGIN, green_corner);
    assert!(messages.is_empty());
    assert!(session.probed().is_empty());
}

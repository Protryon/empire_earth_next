//! The two widgets of the mods' screens ([`super::mod_form`]): [`Drawn`], pieces of pictures and texts at places of the
//! window, and [`Touch`], a place that tells what the pointer does on it.

use std::time::{Duration, Instant};

use ee_iced::controls::draw_bevel_border;
use ee_iced::{Element, PlacedText, UiRenderer};
use iced_core::widget::tree::{self, Tree};
use iced_core::{
    image, layout, mouse, renderer, Border, Clipboard, Color, Event, Layout, Length, Point, Rectangle, Shell, Size,
    Theme, Widget,
};

/// Two presses within this time are a double click.
const DOUBLE_CLICK: Duration = Duration::from_millis(500);

/// A piece of a screen, at its place in the window. Nothing of it shows outside of `clip`.
pub(super) enum Piece {
    Fill { area: Rectangle, clip: Rectangle, color: Color },
    Bevel { area: Rectangle, width: f32, raised: bool },
    Image { handle: image::Handle, area: Rectangle, clip: Rectangle, opacity: f32 },
    Text { text: PlacedText, at: Point, clip: Rectangle },
}

impl Piece {
    /// A layer of the renderer's draws its fills first, then its pictures, then its texts.
    fn rank(&self) -> u8 {
        match self {
            Piece::Fill { .. } | Piece::Bevel { .. } => 0,
            Piece::Image { .. } => 1,
            Piece::Text { .. } => 2,
        }
    }
}

pub(super) struct Drawn(Vec<Piece>);

impl Drawn {
    /// The pieces, each over the ones before it, in as few layers as that takes.
    pub(super) fn layers<'a, M: 'a, R: UiRenderer + 'a>(pieces: Vec<Piece>) -> Vec<Element<'a, M, R>> {
        let mut layers: Vec<Vec<Piece>> = Vec::new();
        for piece in pieces {
            match layers.last_mut() {
                Some(layer) if layer.last().is_some_and(|last| last.rank() <= piece.rank()) => layer.push(piece),
                _ => layers.push(vec![piece]),
            }
        }
        layers.into_iter().map(|pieces| Element::new(Drawn(pieces))).collect()
    }
}

impl<M, R: UiRenderer> Widget<M, Theme, R> for Drawn {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &R, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut R,
        _theme: &Theme,
        _style: &renderer::Style,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        for piece in &self.0 {
            match piece {
                Piece::Fill { area, clip, color } => {
                    if let Some(bounds) = area.intersection(clip).filter(|_| color.a > 0.0) {
                        let quad = renderer::Quad { bounds, border: Border::default(), ..Default::default() };
                        renderer.fill_quad(quad, *color);
                    }
                }
                Piece::Bevel { area, width, raised } => draw_bevel_border(renderer, *area, *width, *raised),
                Piece::Image { handle, area, clip, opacity } => {
                    if let Some(clip) = clip.intersection(viewport) {
                        let picture = image::Image::new(handle.clone()).filter_method(image::FilterMethod::Linear);
                        renderer.draw_image(picture.snap(true).opacity(*opacity), *area, clip);
                    }
                }
                Piece::Text { text, at, clip } => {
                    if let Some(clip) = clip.intersection(viewport) {
                        text.draw_at(renderer, *at, text.color(), clip);
                    }
                }
            }
        }
    }
}

/// What the pointer does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touched {
    Over,
    Out,
    Press,
    /// Let go beside it.
    Release,
    Click(Point),
    RightClick,
    DoubleClick,
    /// The wheel's steps, forward less than 0.
    Wheel(i64),
}

/// A place that tells what the pointer does on it.
pub(super) struct Touch<'a, M> {
    /// Whether it keeps the presses from what lies under it.
    takes: bool,
    tell: Box<dyn Fn(Touched) -> M + 'a>,
}

impl<'a, M> Touch<'a, M> {
    pub(super) fn new(takes: bool, tell: impl Fn(Touched) -> M + 'a) -> Self {
        Touch { takes, tell: Box::new(tell) }
    }
}

#[derive(Default)]
struct TouchState {
    over: bool,
    pressed: bool,
    right_pressed: bool,
    last_press: Option<Instant>,
}

impl<M, R: UiRenderer> Widget<M, Theme, R> for Touch<'_, M> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<TouchState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(TouchState::default())
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &R, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &R,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        _viewport: &Rectangle,
    ) {
        use mouse::Button::{Left, Right};
        let state = tree.state.downcast_mut::<TouchState>();
        let over = cursor.is_over(layout.bounds());
        let mut tell = |touched| shell.publish((self.tell)(touched));
        if over != state.over {
            state.over = over;
            tell(if over { Touched::Over } else { Touched::Out });
        }
        let Event::Mouse(event) = event else { return };
        let heard = match event {
            mouse::Event::ButtonPressed(Left) if over => {
                state.pressed = true;
                tell(Touched::Press);
                let again = state.last_press.is_some_and(|at| at.elapsed() < DOUBLE_CLICK);
                state.last_press = (!again).then(Instant::now);
                if again {
                    tell(Touched::DoubleClick);
                }
                true
            }
            mouse::Event::ButtonReleased(Left) if state.pressed => {
                state.pressed = false;
                tell(cursor.position().filter(|_| over).map_or(Touched::Release, Touched::Click));
                true
            }
            mouse::Event::ButtonPressed(Right) if over => {
                state.right_pressed = true;
                true
            }
            mouse::Event::ButtonReleased(Right) if state.right_pressed => {
                state.right_pressed = false;
                if over {
                    tell(Touched::RightClick);
                }
                true
            }
            mouse::Event::WheelScrolled { delta } if over => {
                let (mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. }) = *delta;
                if y != 0.0 {
                    tell(Touched::Wheel(if y > 0.0 { -1 } else { 1 }));
                }
                true
            }
            _ => false,
        };
        if heard && self.takes {
            shell.capture_event();
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &R,
    ) -> mouse::Interaction {
        if self.takes && cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::None
        }
    }

    fn draw(
        &self,
        _tree: &Tree,
        _renderer: &mut R,
        _theme: &Theme,
        _style: &renderer::Style,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
    }
}

impl<'a, M: 'a, R: UiRenderer + 'a> From<Touch<'a, M>> for Element<'a, M, R> {
    fn from(touch: Touch<'a, M>) -> Self {
        Element::new(touch)
    }
}

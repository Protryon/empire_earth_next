//! The lobby's buttons: the ordinary one with a text, and the one that is a picture.

use super::*;

/// Interactive lobby 9-slice button or tab (`Tabs.png`, `OptionButtons.png`, `MenuButtons.png`).
pub struct LobbyButton<M> {
    frames: LobbyButtonFrames,
    label: String,
    font: Font,
    text_size: f32,
    single_line: bool,
    sx: f32,
    sy: f32,
    active: bool,
    default: bool,
    disabled: bool,
    translucent: bool,
    on_press: Option<M>,
    /// the label laid out by the lobby's font (`lobby_screens::fonts::lobby_label`) and its size: drawn centred on whole
    /// pixels instead of `label`
    placed: Option<(ee_iced::PlacedText, Size)>,
}

#[derive(Default)]
pub(super) struct ButtonState {
    pub(super) pressed: bool,
}

impl<M> LobbyButton<M> {
    pub fn new(frames: LobbyButtonFrames, label: impl Into<String>, text_size: f32, sx: f32, sy: f32) -> Self {
        LobbyButton {
            frames,
            label: label.into(),
            font: theme::sans(iced_core::font::Weight::Bold),
            text_size,
            single_line: false,
            sx,
            sy,
            active: false,
            default: false,
            disabled: false,
            translucent: false,
            on_press: None,
            placed: None,
        }
    }

    /// Draws `label` (laid out by the lobby's font, `size` its text width and line height) centred, the lobby's
    /// `Button` text placement (whole pixels), instead of the label text.
    pub fn placed(mut self, label: Option<(ee_iced::PlacedText, Size)>) -> Self {
        self.placed = label;
        self
    }

    /// Draws the label in the lobby's `font` (`lobby_screens::fonts::lobby_label`: whole pixels on or off where the lobby is
    /// drawn 1:1) when it fits on one line `max_width` wide; else as before, iced's text in `font`'s size.
    pub fn lobby_font(mut self, cache: &FontCache, font: LobbyFont, scale: f32, max_width: f32) -> Self {
        self.text_size = font.px(scale) as f32;
        self.font =
            theme::sans(if font.bold { iced_core::font::Weight::Bold } else { iced_core::font::Weight::Normal });
        let label = super::super::fonts::lobby_label(cache, font, scale, &self.label, TEXT_NORMAL);
        self.placed = label.filter(|(_, size)| size.width <= max_width);
        self
    }

    /// The dialog's default button (`ButtonState: Default`, the skin's fifth frame: a gold border, white text).
    pub fn default_button(mut self, default: bool) -> Self {
        self.default = default;
        self
    }

    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn translucent(mut self, translucent: bool) -> Self {
        self.translucent = translucent;
        self
    }

    pub fn single_line(mut self, single_line: bool) -> Self {
        self.single_line = single_line;
        self
    }

    pub fn on_press(mut self, msg: M) -> Self {
        self.on_press = Some(msg);
        self
    }

    pub fn on_press_maybe(mut self, msg: Option<M>) -> Self {
        self.on_press = msg;
        self
    }
}

impl<M: Clone, R: UiRenderer> Widget<M, iced_core::Theme, R> for LobbyButton<M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<ButtonState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(ButtonState::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &R, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.resolve(Length::Fill, Length::Fill, Size::ZERO))
    }

    fn operate(
        &mut self,
        _tree: &mut Tree,
        layout: Layout<'_>,
        _renderer: &R,
        operation: &mut dyn iced_core::widget::Operation,
    ) {
        operation.text(None, layout.bounds(), &self.label);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &R,
        _clipboard: &mut dyn iced_core::Clipboard,
        shell: &mut Shell<'_, M>,
        _viewport: &Rectangle,
    ) {
        if self.disabled || self.on_press.is_none() {
            return;
        }
        let state = tree.state.downcast_mut::<ButtonState>();
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if cursor.is_over(layout.bounds()) => {
                state.pressed = true;
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.pressed => {
                state.pressed = false;
                if cursor.is_over(layout.bounds()) {
                    if let Some(msg) = &self.on_press {
                        shell.publish(msg.clone());
                    }
                }
                shell.capture_event();
            }
            _ => {}
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut R,
        _theme: &iced_core::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let state = tree.state.downcast_ref::<ButtonState>();
        let hovered = !self.disabled && self.on_press.is_some() && cursor.is_over(bounds);
        let (frame_idx, color) = if self.disabled {
            (2, TEXT_DISABLED)
        } else if self.active || state.pressed {
            (1, TEXT_ACTIVE)
        } else if hovered {
            (3, TEXT_ACTIVE)
        } else if self.default {
            (4, TEXT_NORMAL)
        } else {
            (0, TEXT_NORMAL)
        };
        if self.translucent {
            renderer.fill_quad(
                renderer::Quad { bounds, border: Border::default(), shadow: Default::default(), snap: false },
                Background::Color(TRANSLUCENT_BG),
            );
        }
        self.frames.frames[frame_idx].draw(renderer, bounds, self.sx, self.sy, viewport);

        if let Some((placed, text_size)) = &self.placed {
            let origin = Point::new(
                (bounds.x + (bounds.width - text_size.width) / 2.0).floor(),
                (bounds.y + (bounds.height - text_size.height) / 2.0).floor(),
            );
            placed.draw_at(renderer, origin, color, *viewport);
            return;
        }
        let pad_x = if self.single_line {
            (4.0 * self.sx).round()
        } else if bounds.width > 96.0 * self.sx {
            (14.0 * self.sx).round()
        } else {
            (4.0 * self.sx).round()
        };
        let text_bounds = Size::new((bounds.width - pad_x * 2.0).max(1.0), bounds.height.max(1.0));
        renderer.fill_text(
            text::Text {
                content: self.label.clone(),
                bounds: text_bounds,
                size: Pixels(self.text_size.max(8.0)),
                line_height: text::LineHeight::Relative(1.15),
                font: self.font,
                align_x: text::Alignment::Center,
                align_y: alignment::Vertical::Center,
                shaping: text::Shaping::Advanced,
                wrapping: if self.single_line { text::Wrapping::None } else { text::Wrapping::Word },
            },
            Point::new(bounds.center_x(), bounds.center_y()),
            color,
            *viewport,
        );
    }
}

impl<'a, M: Clone + 'a, R: UiRenderer + 'a> From<LobbyButton<M>> for Element<'a, M, R> {
    fn from(w: LobbyButton<M>) -> Self {
        Element::new(w)
    }
}

/// Interactive 4-state sprite button (`CloseButton.png`).
pub struct LobbySpriteButton<M> {
    frames: LobbySimpleFrames,
    on_press: Option<M>,
}

impl<M> LobbySpriteButton<M> {
    pub fn new(frames: LobbySimpleFrames, on_press: Option<M>) -> Self {
        LobbySpriteButton { frames, on_press }
    }
}

impl<M: Clone, R: UiRenderer> Widget<M, iced_core::Theme, R> for LobbySpriteButton<M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<ButtonState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(ButtonState::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &R, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.resolve(Length::Fill, Length::Fill, Size::ZERO))
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &R,
        _clipboard: &mut dyn iced_core::Clipboard,
        shell: &mut Shell<'_, M>,
        _viewport: &Rectangle,
    ) {
        if self.on_press.is_none() {
            return;
        }
        let state = tree.state.downcast_mut::<ButtonState>();
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if cursor.is_over(layout.bounds()) => {
                state.pressed = true;
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.pressed => {
                state.pressed = false;
                if cursor.is_over(layout.bounds()) {
                    if let Some(msg) = &self.on_press {
                        shell.publish(msg.clone());
                    }
                }
                shell.capture_event();
            }
            _ => {}
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut R,
        _theme: &iced_core::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let b = layout.bounds();
        let Some(clip) = b.intersection(viewport) else { return };
        let state = tree.state.downcast_ref::<ButtonState>();
        let idx = if self.on_press.is_none() {
            2
        } else if state.pressed {
            1
        } else if cursor.is_over(b) {
            3
        } else {
            0
        };
        let pic =
            image::Image::new(self.frames.frames[idx].clone()).filter_method(image::FilterMethod::Nearest).snap(true);
        renderer.draw_image(pic, b, clip);
    }
}

impl<'a, M: Clone + 'a, R: UiRenderer + 'a> From<LobbySpriteButton<M>> for Element<'a, M, R> {
    fn from(w: LobbySpriteButton<M>) -> Self {
        Element::new(w)
    }
}

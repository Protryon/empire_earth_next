//! The check box.

use super::*;

/// Interactive lobby checkbox or radio button (`Checkbox.png` / `Radio.png` 20x20 sprite + label).
pub struct LobbyCheck<M> {
    frames: LobbyCheckFrames,
    checked: bool,
    disabled: bool,
    label: String,
    text_size: f32,
    sx: f32,
    sy: f32,
    on_press: Option<M>,
    /// the label in the lobby's font (`lobby_screens::fonts::lobby_label`) and its size, drawn instead of `label`
    placed: Option<(ee_iced::PlacedText, Size)>,
}

impl<M> LobbyCheck<M> {
    /// Draws the label in the lobby's `font` (`lobby_screens::fonts::lobby_label`: whole pixels on or off where the lobby is
    /// drawn 1:1), centred on the box's row beside it.
    pub fn lobby_font(mut self, cache: &FontCache, font: LobbyFont, scale: f32) -> Self {
        self.text_size = font.px(scale) as f32;
        self.placed = super::super::fonts::lobby_label(cache, font, scale, &self.label, TEXT_NORMAL);
        self
    }

    pub fn new(
        frames: LobbyCheckFrames,
        checked: bool,
        label: impl Into<String>,
        text_size: f32,
        sx: f32,
        sy: f32,
    ) -> Self {
        LobbyCheck {
            frames,
            checked,
            disabled: false,
            label: label.into(),
            text_size,
            sx,
            sy,
            on_press: None,
            placed: None,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_press_maybe(mut self, msg: Option<M>) -> Self {
        self.on_press = msg;
        self
    }
}

impl<M: Clone, R: UiRenderer> Widget<M, iced_core::Theme, R> for LobbyCheck<M> {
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
        let Some(clip) = bounds.intersection(viewport) else { return };
        let state = tree.state.downcast_ref::<ButtonState>();
        let hovered = !self.disabled && self.on_press.is_some() && cursor.is_over(bounds);
        let base = if self.checked { 4 } else { 0 };
        let offset = if self.disabled {
            2
        } else if state.pressed {
            1
        } else if hovered {
            3
        } else {
            0
        };
        let icon_w = (20.0 * self.sx).round().max(10.0);
        let icon_h = (20.0 * self.sy).round().max(10.0);
        let icon_y = (bounds.y + (bounds.height - icon_h) * 0.5).round();
        let icon_rect = Rectangle { x: bounds.x.round(), y: icon_y, width: icon_w, height: icon_h };
        let pic = image::Image::new(self.frames.frames[base + offset].clone())
            .filter_method(image::FilterMethod::Nearest)
            .snap(true);
        renderer.draw_image(pic, icon_rect, clip);

        if let Some((placed, size)) = &self.placed {
            let text_x = icon_rect.x + icon_rect.width + (4.0 * self.sx).round();
            let text_y = (bounds.y + (bounds.height - size.height) / 2.0).floor();
            placed.draw_at(renderer, Point::new(text_x, text_y), TEXT_NORMAL, *viewport);
        } else if !self.label.is_empty() {
            let text_x = icon_rect.x + icon_rect.width + (4.0 * self.sx).round();
            let text_w = (bounds.x + bounds.width - text_x).max(1.0);
            renderer.fill_text(
                text::Text {
                    content: self.label.clone(),
                    bounds: Size::new(text_w, bounds.height.max(1.0)),
                    size: Pixels(self.text_size.max(8.0)),
                    line_height: text::LineHeight::Relative(1.1),
                    font: theme::sans(iced_core::font::Weight::Normal),
                    align_x: text::Alignment::Left,
                    align_y: alignment::Vertical::Center,
                    shaping: text::Shaping::Advanced,
                    wrapping: text::Wrapping::None,
                },
                Point::new(text_x, bounds.center_y()),
                TEXT_NORMAL,
                *viewport,
            );
        }
    }
}

impl<'a, M: Clone + 'a, R: UiRenderer + 'a> From<LobbyCheck<M>> for Element<'a, M, R> {
    fn from(w: LobbyCheck<M>) -> Self {
        Element::new(w)
    }
}

//! The status bars and the progress over a portrait.

use super::*;

/// Toolkit-style status bar (HP / energy / progress) with optional left icon, top/bottom value labels,
/// proportional fill, and optional upgradeable backdrop.
pub struct HudStatusBar {
    fraction: f32,
    fill_color: Color,
    track_color: Color,
    border_color: Color,
    icon: Option<image::Handle>,
    show_backdrop: bool,
    text: String,
    value_top: String,
    value_bottom: String,
    font: iced_core::Font,
    text_size: f32,
    text_color: Color,
    width: Length,
    height: Length,
    exclude_rects: Vec<Rectangle>,
}

impl HudStatusBar {
    pub fn new(fraction: f32, fill_color: Color, track_color: Color, border_color: Color) -> Self {
        Self {
            fraction: fraction.clamp(0.0, 1.0),
            fill_color,
            track_color,
            border_color,
            icon: None,
            show_backdrop: true,
            text: String::new(),
            value_top: String::new(),
            value_bottom: String::new(),
            font: iced_core::Font::DEFAULT,
            text_size: 11.0,
            text_color: Color::WHITE,
            width: Length::Fill,
            height: Length::Fill,
            exclude_rects: Vec::new(),
        }
    }

    /// Excludes covering dialog rectangles from status-bar text draws (matching `UIForm::DrawClippedText`).
    pub fn clip_text_outside(mut self, rects: Vec<Rectangle>) -> Self {
        self.exclude_rects = rects;
        self
    }

    pub fn icon(mut self, icon: Option<image::Handle>) -> Self {
        self.icon = icon;
        self
    }

    pub fn show_backdrop(mut self, show: bool) -> Self {
        self.show_backdrop = show;
        self
    }

    /// Toolkit `EEUIFMGStatusBar` two-line right-aligned values (`value_top` above the bar, `value_bottom` below).
    pub fn values(
        mut self,
        value_top: impl Into<String>,
        value_bottom: impl Into<String>,
        font: iced_core::Font,
        size: f32,
        color: Color,
    ) -> Self {
        self.value_top = value_top.into();
        self.value_bottom = value_bottom.into();
        self.font = font;
        self.text_size = size;
        self.text_color = color;
        self
    }

    pub fn text(mut self, text: impl Into<String>, font: iced_core::Font, size: f32, color: Color) -> Self {
        self.text = text.into();
        self.font = font;
        self.text_size = size;
        self.text_color = color;
        self
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }
}

impl<M, R: crate::UiRenderer> Widget<M, iced_core::Theme, R> for HudStatusBar {
    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &R, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.resolve(self.width, self.height, Size::ZERO))
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut R,
        _theme: &iced_core::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let Some(clip) = bounds.intersection(viewport) else { return };

        let toolkit_mode = self.icon.is_some() || !self.value_top.is_empty() || !self.value_bottom.is_empty();
        if toolkit_mode {
            // Match `EEUIFMGStatusBar` (`status_bar_calls.rs`): optional upgradeable backdrop, left square icon,
            // thin centered bar at `inset = height * 0.46`, top-right `value_top`, bottom-right `value_bottom`.
            if self.show_backdrop {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds,
                        border: Border { color: self.border_color, width: 1.0, radius: 0.0.into() },
                        ..renderer::Quad::default()
                    },
                    Background::Color(self.track_color),
                );
            }
            let border = 1.0;
            let icon_size = (bounds.width.min(bounds.height) - (border * 2.0 + 0.125)).max(1.0);
            if let Some(icon) = &self.icon {
                let icon_rect = Rectangle {
                    x: (bounds.x + border).round(),
                    y: (bounds.y + border).round(),
                    width: icon_size.round() + 1.0,
                    height: icon_size.round() + 1.0,
                };
                let picture = image::Image::new(icon.clone()).filter_method(image::FilterMethod::Linear).snap(true);
                renderer.draw_image(picture, icon_rect, clip);
            }
            let inset = bounds.height * 0.46;
            let bar_left = (bounds.x + icon_size).round();
            let bar_right = (bounds.x + bounds.width - (border + 2.0)).round();
            let bar_top = (bounds.y + inset).round();
            let bar_bottom = ((bounds.y + bounds.height - inset).round() + 1.0).max(bar_top + 2.0);
            let bar_w = (bar_right - bar_left).max(0.0);
            let bar_h = (bar_bottom - bar_top).max(2.0);
            if bar_w > 1.0 {
                let bar_rect = Rectangle { x: bar_left, y: bar_top, width: bar_w, height: bar_h };
                renderer.fill_quad(
                    renderer::Quad { bounds: bar_rect, ..renderer::Quad::default() },
                    Background::Color(Color::from_rgb8(116, 116, 116)),
                );
                let fill_w = (bar_w * self.fraction).round();
                if fill_w > 0.5 {
                    let fill_rect = Rectangle { x: bar_left, y: bar_top, width: fill_w, height: bar_h };
                    renderer.fill_quad(
                        renderer::Quad { bounds: fill_rect, ..renderer::Quad::default() },
                        Background::Color(self.fill_color),
                    );
                }
            }
            let text_right = bounds.x + bounds.width - border;
            let text_w = (bounds.width - border * 2.0).max(1.0);
            let pieces =
                if self.exclude_rects.is_empty() { vec![clip] } else { subtract_rects(clip, &self.exclude_rects) };
            if !self.value_top.is_empty() {
                let top_h = (bar_top - (bounds.y + border + 2.0)).max(self.text_size);
                for piece in &pieces {
                    let text_val = iced_core::Text {
                        content: self.value_top.clone(),
                        bounds: Size::new(text_w, top_h),
                        size: Pixels(self.text_size),
                        line_height: text::LineHeight::default(),
                        font: self.font,
                        align_x: text::Alignment::Right,
                        align_y: alignment::Vertical::Center,
                        shaping: text::Shaping::Advanced,
                        wrapping: text::Wrapping::None,
                    };
                    let pos = Point::new(text_right, bounds.y + border + 2.0 + top_h * 0.5);
                    if self.exclude_rects.is_empty() {
                        renderer.fill_text(text_val, pos, self.text_color, *piece);
                    } else {
                        renderer.with_layer(*piece, |r| r.fill_text(text_val, pos, self.text_color, clip));
                    }
                }
            }
            if !self.value_bottom.is_empty() {
                let bot_top = bar_bottom + 2.0;
                let bot_h = (bounds.y + bounds.height - border - bot_top).max(self.text_size);
                for piece in &pieces {
                    let text_val = iced_core::Text {
                        content: self.value_bottom.clone(),
                        bounds: Size::new(text_w, bot_h),
                        size: Pixels(self.text_size),
                        line_height: text::LineHeight::default(),
                        font: self.font,
                        align_x: text::Alignment::Right,
                        align_y: alignment::Vertical::Center,
                        shaping: text::Shaping::Advanced,
                        wrapping: text::Wrapping::None,
                    };
                    let pos = Point::new(text_right, bot_top + bot_h * 0.5);
                    if self.exclude_rects.is_empty() {
                        renderer.fill_text(text_val, pos, self.text_color, *piece);
                    } else {
                        renderer.with_layer(*piece, |r| r.fill_text(text_val, pos, self.text_color, clip));
                    }
                }
            }
            return;
        }

        if self.show_backdrop {
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border: Border { color: self.border_color, width: 1.0, radius: 0.0.into() },
                    ..renderer::Quad::default()
                },
                Background::Color(self.track_color),
            );
        }
        let inner_w = (bounds.width - 2.0).max(0.0) * self.fraction;
        let inner_h = (bounds.height - 2.0).max(0.0);
        if inner_w > 0.5 && inner_h > 0.5 {
            let fill_rect = Rectangle { x: bounds.x + 1.0, y: bounds.y + 1.0, width: inner_w, height: inner_h };
            renderer.fill_quad(
                renderer::Quad { bounds: fill_rect, ..renderer::Quad::default() },
                Background::Color(self.fill_color),
            );
        }
        if !self.text.is_empty() {
            let pieces =
                if self.exclude_rects.is_empty() { vec![clip] } else { subtract_rects(clip, &self.exclude_rects) };
            for piece in &pieces {
                let text_val = iced_core::Text {
                    content: self.text.clone(),
                    bounds: bounds.size(),
                    size: Pixels(self.text_size),
                    line_height: text::LineHeight::default(),
                    font: self.font,
                    align_x: text::Alignment::Center,
                    align_y: alignment::Vertical::Center,
                    shaping: text::Shaping::Advanced,
                    wrapping: text::Wrapping::None,
                };
                let pos = Point::new(bounds.center_x(), bounds.center_y());
                if self.exclude_rects.is_empty() {
                    renderer.fill_text(text_val, pos, self.text_color, *piece);
                } else {
                    renderer.with_layer(*piece, |r| r.fill_text(text_val, pos, self.text_color, clip));
                }
            }
        }
    }
}

impl<'a, M: 'a, R: crate::UiRenderer + 'a> From<HudStatusBar> for Element<'a, M, iced_core::Theme, R> {
    fn from(w: HudStatusBar) -> Self {
        Element::new(w)
    }
}

// =====================================================================================================================
// PortraitProgressOverlay (`EEUICPortrait::DrawPolygons` training/research & improvement bars)
// =====================================================================================================================

/// Translucent training/research (green) and unit-improvement (yellow) progress bars drawn over the
/// selected unit/building portrait (`EEUICPortrait`), with a translucent red remainder.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PortraitProgressOverlay {
    /// Training / research progress (`0.0..=1.0`), rendered in translucent green + red remainder.
    pub training: Option<f32>,
    /// Unit-type improvement progress (`0.0..=1.0`), rendered in translucent yellow + red remainder.
    pub improvement: Option<f32>,
}

impl PortraitProgressOverlay {
    const TRAINING_COLOR: Color = Color::from_rgba(0.15, 1.0, 0.15, 0.5);
    const IMPROVEMENT_COLOR: Color = Color::from_rgba(1.0, 1.0, 0.15, 0.5);
    const REMAINDER_COLOR: Color = Color::from_rgba(1.0, 0.15, 0.15, 0.5);

    pub const fn new(training: Option<f32>, improvement: Option<f32>) -> Self {
        Self { training, improvement }
    }

    fn draw_bar<R: crate::UiRenderer>(renderer: &mut R, rect: Rectangle, frac: f32, fill: Color) {
        let f = frac.clamp(0.0, 1.0);
        let split_x = (rect.width * f).clamp(0.0, rect.width);
        if split_x > 0.0 {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle { x: rect.x, y: rect.y, width: split_x, height: rect.height },
                    ..renderer::Quad::default()
                },
                Background::Color(fill),
            );
        }
        let rem_w = (rect.width - split_x).max(0.0);
        if rem_w > 0.0 {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle { x: rect.x + split_x, y: rect.y, width: rem_w, height: rect.height },
                    ..renderer::Quad::default()
                },
                Background::Color(Self::REMAINDER_COLOR),
            );
        }
    }
}

impl<M, R: crate::UiRenderer> Widget<M, iced_core::Theme, R> for PortraitProgressOverlay {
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
        _theme: &iced_core::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        if bounds.width <= 0.0 || bounds.height <= 0.0 {
            return;
        }
        let Some(clip) = bounds.intersection(viewport) else { return };
        // Draw in a dedicated layer so the translucent progress quads composite ON TOP OF the portrait image
        // (`iced_wgpu` draws same-layer quads before same-layer images).
        renderer.with_layer(clip, |renderer| match (self.training, self.improvement) {
            (Some(t), Some(i)) => {
                let half_h = bounds.height * 0.5;
                Self::draw_bar(
                    renderer,
                    Rectangle { x: bounds.x, y: bounds.y, width: bounds.width, height: half_h },
                    t,
                    Self::TRAINING_COLOR,
                );
                Self::draw_bar(
                    renderer,
                    Rectangle {
                        x: bounds.x,
                        y: bounds.y + half_h,
                        width: bounds.width,
                        height: bounds.height - half_h,
                    },
                    i,
                    Self::IMPROVEMENT_COLOR,
                );
            }
            (Some(t), None) => {
                Self::draw_bar(renderer, bounds, t, Self::TRAINING_COLOR);
            }
            (None, Some(i)) => {
                Self::draw_bar(renderer, bounds, i, Self::IMPROVEMENT_COLOR);
            }
            (None, None) => {}
        });
    }
}

impl<'a, M: 'a, R: crate::UiRenderer + 'a> From<PortraitProgressOverlay> for Element<'a, M, iced_core::Theme, R> {
    fn from(w: PortraitProgressOverlay) -> Self {
        Element::new(w)
    }
}

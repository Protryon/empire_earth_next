//! The skin's pictures: a tiled one, and the button made of them.

use super::*;
use crate::skin::TileCache;

/// Draws `handle` stretched or tiled (`across` x `down`) across its layout bounds, clipped cleanly to `bounds`.
pub struct TiledSprite {
    handle: image::Handle,
    across: f32,
    down: f32,
    filter: image::FilterMethod,
    width: Length,
    height: Length,
}

impl TiledSprite {
    /// A single stretched sprite (`across = 1.0`, `down = 1.0`).
    pub fn single(handle: image::Handle) -> Self {
        Self {
            handle,
            across: 1.0,
            down: 1.0,
            filter: image::FilterMethod::Linear,
            width: Length::Fill,
            height: Length::Fill,
        }
    }

    /// A sprite tiled `across` times horizontally and `down` times vertically (`UIStretchedTiledBackground`).
    pub fn tiled(handle: image::Handle, across: f32, down: f32) -> Self {
        Self {
            handle,
            across: across.abs().max(0.01),
            down: down.abs().max(0.01),
            filter: image::FilterMethod::Linear,
            width: Length::Fill,
            height: Length::Fill,
        }
    }

    /// Sets the texture sampling filter (`Nearest` for `EEButtonObject` icons, `Linear` for UI chrome).
    pub fn filter_method(mut self, filter: image::FilterMethod) -> Self {
        self.filter = filter;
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

impl<M, R: crate::UiRenderer> Widget<M, iced_core::Theme, R> for TiledSprite {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<TileCache>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(TileCache::default())
    }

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
        if bounds.width <= 0.0 || bounds.height <= 0.0 {
            return;
        }
        // The original stretched tiles use inclusive `rect.width() = bounds.width - 1.0`,
        // tile span `w = rect_w / across`, stride `w + 1.0`, each tile's `[x, x + w]` rounded to nearest inclusive
        // pixel (`+ 1.0` exclusive). Single-tile sprites (`across == 1.0`, `down == 1.0`) fill `bounds` directly.
        if (self.across - 1.0).abs() < 1e-4 && (self.down - 1.0).abs() < 1e-4 {
            let picture = image::Image::new(self.handle.clone()).filter_method(self.filter).snap(true);
            renderer.draw_image(picture, bounds, clip);
            return;
        }
        let rect_w = (bounds.width - 1.0).max(0.0);
        let rect_h = (bounds.height - 1.0).max(0.0);
        let tile_w = rect_w / self.across;
        let tile_h = rect_h / self.down;
        let stride_x = tile_w + 1.0;
        let stride_y = tile_h + 1.0;
        let cols = if self.across <= 1.0 { 1 } else { ((rect_w / stride_x).floor() as u32 + 1).clamp(1, 64) };
        let rows = if self.down <= 1.0 { 1 } else { ((rect_h / stride_y).floor() as u32 + 1).clamp(1, 64) };

        // Use the very same edge for the end of one span and the start
        // of the next, including at half-pixel boundaries.
        let tiles = (0..rows).flat_map(|row| {
            let y = (bounds.y + row as f32 * stride_y).round();
            let height = (bounds.y + (row + 1) as f32 * stride_y).round() - y;
            (0..cols).filter_map(move |col| {
                let x = (bounds.x + col as f32 * stride_x).round();
                let width = (bounds.x + (col + 1) as f32 * stride_x).round() - x;
                (width > 0. && height > 0.).then_some(Rectangle { x, y, width, height })
            })
        });
        let x = bounds.x.round();
        let y = bounds.y.round();
        let target = Rectangle {
            x,
            y,
            width: (bounds.x + bounds.width).round() - x,
            height: (bounds.y + bounds.height).round() - y,
        };
        if renderer.precompose_spans() {
            let cache = _tree.state.downcast_ref::<TileCache>();
            if let Some(frame) = cache.fit(&self.handle, self.filter, target, [self.across, self.down], tiles.clone()) {
                renderer.draw_image(image::Image::new(frame).filter_method(self.filter).snap(true), target, clip);
                return;
            }
        }
        for tile in tiles {
            renderer.draw_image(
                image::Image::new(self.handle.clone()).filter_method(self.filter).snap(true),
                tile,
                clip,
            );
        }
    }
}

impl<'a, M: 'a, R: crate::UiRenderer + 'a> From<TiledSprite> for Element<'a, M, iced_core::Theme, R> {
    fn from(w: TiledSprite) -> Self {
        Element::new(w)
    }
}

// =====================================================================================================================
// SpriteButton
// =====================================================================================================================

/// Click payload emitted by [`SpriteButton::on_click`], preserving mouse button and keyboard modifiers
/// (e.g. right-click to dequeue, Shift+click to queue 5).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ButtonClick {
    pub right_button: bool,
    pub double: bool,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

#[derive(Default)]
struct SpriteButtonState {
    last_click: Option<mouse::Click>,
    pressed: Option<keyboard::Modifiers>,
    right_pressed: Option<keyboard::Modifiers>,
    hovered: bool,
    modifiers: keyboard::Modifiers,
}

/// Interactive HUD button drawn from sprite cuts (`normal` / `pressed`), with optional overlay icon and label.
pub struct SpriteButton<'a, M> {
    pub(super) key: &'static str,
    underlay: Option<image::Handle>,
    dither: Option<image::Handle>,
    normal: Option<image::Handle>,
    pressed: Option<image::Handle>,
    pub(super) overlay: Option<image::Handle>,
    pub(super) backdrop: Option<Color>,
    pub(super) border_color: Option<Color>,
    pub(super) border_width: f32,
    pub(super) label: String,
    count_label: String,
    pub(super) font: iced_core::Font,
    pub(super) text_size: f32,
    pub(super) text_color: Color,
    pub(super) text_shadow: Option<f32>,
    pub(super) align_x: text::Alignment,
    disabled: bool,
    allow_cancel: bool,
    face_opacity: f32,
    pub(super) width: Length,
    pub(super) height: Length,
    on_press: Option<M>,
    pub(super) on_click: Option<Box<dyn Fn(ButtonClick) -> M + 'a>>,
}

impl<'a, M: Clone> SpriteButton<'a, M> {
    pub fn new(key: &'static str) -> Self {
        Self {
            key,
            underlay: None,
            dither: None,
            normal: None,
            pressed: None,
            overlay: None,
            backdrop: None,
            border_color: None,
            border_width: 0.0,
            label: String::new(),
            count_label: String::new(),
            font: iced_core::Font::DEFAULT,
            text_size: 12.0,
            text_color: Color::WHITE,
            text_shadow: None,
            align_x: text::Alignment::Center,
            disabled: false,
            allow_cancel: false,
            face_opacity: 1.0,
            width: Length::Fill,
            height: Length::Fill,
            on_press: None,
            on_click: None,
        }
    }

    /// Fade the normal face, backdrop and border of an alert. Pressing it restores full opacity.
    pub fn face_opacity(mut self, opacity: f32) -> Self {
        self.face_opacity = opacity;
        self
    }

    /// Icon image drawn full-bleed UNDER the normal/pressed border sprite (e.g. `EEUIFMGStatusButton` icon).
    pub fn underlay(mut self, handle: Option<image::Handle>) -> Self {
        self.underlay = handle;
        self
    }

    /// Dither image drawn over `underlay` (under the border) when `disabled` is true.
    pub fn dither(mut self, handle: Option<image::Handle>) -> Self {
        self.dither = handle;
        self
    }

    /// Build-queue count drawn at the top-left corner `(x + 3, y + 1)`.
    pub fn count_label(mut self, label: impl Into<String>, font: iced_core::Font, size: f32) -> Self {
        self.count_label = label.into();
        self.font = font;
        self.text_size = size;
        self
    }

    /// Enables the toolkit `mStyle10` 1 px down-right drop shadow on button text (`tahoma_12_shadow`).
    pub fn text_shadow(mut self, offset: Option<f32>) -> Self {
        self.text_shadow = offset;
        self
    }

    pub fn normal(mut self, handle: Option<image::Handle>) -> Self {
        self.normal = handle;
        self
    }

    pub fn pressed(mut self, handle: Option<image::Handle>) -> Self {
        self.pressed = handle;
        self
    }

    pub fn overlay(mut self, handle: Option<image::Handle>) -> Self {
        self.overlay = handle;
        self
    }

    pub fn backdrop(mut self, color: Option<Color>) -> Self {
        self.backdrop = color;
        self
    }

    pub fn border(mut self, color: Color, width: f32) -> Self {
        self.border_color = Some(color);
        self.border_width = width;
        self
    }

    pub fn label(mut self, label: impl Into<String>, font: iced_core::Font, size: f32, color: Color) -> Self {
        self.label = label.into();
        self.font = font;
        self.text_size = size;
        self.text_color = color;
        self
    }

    pub fn align_x(mut self, align_x: text::Alignment) -> Self {
        self.align_x = align_x;
        self
    }

    /// A queued item can still be cancelled when buying another is disabled.
    pub fn allow_cancel(mut self, allow: bool) -> Self {
        self.allow_cancel = allow;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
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

    pub fn on_press(mut self, message: M) -> Self {
        self.on_press = Some(message);
        self
    }

    /// Click callback receiving both left and right mouse button releases along with keyboard modifiers.
    pub fn on_click(mut self, click: impl Fn(ButtonClick) -> M + 'a) -> Self {
        self.on_click = Some(Box::new(click));
        self
    }
}

impl<M: Clone, R: crate::UiRenderer> Widget<M, iced_core::Theme, R> for SpriteButton<'_, M> {
    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<SpriteButtonState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(SpriteButtonState::default())
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &R, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.resolve(self.width, self.height, Size::ZERO))
    }

    fn operate(&mut self, _tree: &mut Tree, layout: Layout<'_>, _renderer: &R, operation: &mut dyn Operation) {
        if !self.key.is_empty() {
            let mut tag = ProbeTag { key: self.key, label: self.label.clone() };
            operation.custom(None, layout.bounds(), &mut tag);
        }
        if !self.label.is_empty() {
            operation.text(None, layout.bounds(), &self.label);
        }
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
        let state = tree.state.downcast_mut::<SpriteButtonState>();
        if let Event::Keyboard(keyboard::Event::ModifiersChanged(mods)) = event {
            state.modifiers = *mods;
        }
        let over = cursor.is_over(layout.bounds());
        state.hovered = over;
        if self.disabled {
            state.pressed = None;
            if !self.allow_cancel {
                state.right_pressed = None;
                return;
            }
        }
        let interactive = !self.disabled && (self.on_press.is_some() || self.on_click.is_some());
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over && interactive => {
                state.pressed = Some(state.modifiers);
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                let Some(start) = state.pressed.take() else { return };
                if over {
                    if let Some(on_click) = &self.on_click {
                        let click = mouse::Click::new(
                            cursor.position().unwrap_or(layout.bounds().center()),
                            mouse::Button::Left,
                            state.last_click,
                        );
                        state.last_click = Some(click);
                        shell.publish(on_click(ButtonClick {
                            right_button: false,
                            double: click.kind() == mouse::click::Kind::Double,
                            // Releasing Shift a moment before the mouse still batches this click.
                            shift: start.shift() || state.modifiers.shift(),
                            ctrl: state.modifiers.control(),
                            alt: state.modifiers.alt(),
                        }));
                    } else if let Some(m) = self.on_press.clone() {
                        shell.publish(m);
                    }
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) if over && self.on_click.is_some() => {
                state.right_pressed = Some(state.modifiers);
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Right)) => {
                let Some(start) = state.right_pressed.take() else { return };
                if over {
                    if let Some(on_click) = &self.on_click {
                        state.last_click = None;
                        shell.publish(on_click(ButtonClick {
                            right_button: true,
                            double: false,
                            shift: start.shift() || state.modifiers.shift(),
                            ctrl: state.modifiers.control(),
                            alt: state.modifiers.alt(),
                        }));
                    }
                    shell.capture_event();
                }
            }
            _ => {}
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
        if (!self.disabled || self.allow_cancel)
            && (self.on_press.is_some() || self.on_click.is_some())
            && cursor.is_over(layout.bounds())
        {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::None
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut R,
        _theme: &iced_core::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let Some(clip) = bounds.intersection(viewport) else { return };
        let state = tree.state.downcast_ref::<SpriteButtonState>();
        let is_pressed = state.pressed.is_some() && state.hovered;
        let opacity = if is_pressed { 1.0 } else { self.face_opacity };
        let fade = |color: Color| Color { a: color.a * opacity, ..color };

        if self.backdrop.is_some() || self.border_color.is_some() {
            let border = match self.border_color.map(fade) {
                Some(color) => Border { color, width: self.border_width, radius: 0.0.into() },
                None => Border::default(),
            };
            renderer.fill_quad(
                renderer::Quad { bounds, border, ..renderer::Quad::default() },
                Background::Color(fade(self.backdrop.unwrap_or(Color::TRANSPARENT))),
            );
        }

        if let Some(underlay) = &self.underlay {
            // `EEButtonObject` sets `MinFilterMode = 0, MagFilterMode = 0` (`db_media.rs`): point-sampled icons.
            let picture = image::Image::new(underlay.clone()).filter_method(image::FilterMethod::Nearest).snap(true);
            renderer.draw_image(picture, bounds, clip);
            if self.disabled {
                if let Some(dither) = &self.dither {
                    renderer.with_layer(clip, |renderer| {
                        let dp =
                            image::Image::new(dither.clone()).filter_method(image::FilterMethod::Linear).snap(true);
                        renderer.draw_image(dp, bounds, clip);
                    });
                }
            }
        }

        let sprite = if is_pressed { self.pressed.as_ref().or(self.normal.as_ref()) } else { self.normal.as_ref() };
        if let Some(handle) = sprite {
            let picture = image::Image::new(handle.clone())
                .filter_method(image::FilterMethod::Linear)
                .snap(true)
                .opacity(opacity);
            if self.underlay.is_some() {
                renderer.with_layer(clip, |renderer| renderer.draw_image(picture, bounds, clip));
            } else {
                renderer.draw_image(picture, bounds, clip);
            }
        }

        if let Some(overlay) = &self.overlay {
            let inset = (bounds.width.min(bounds.height) * 0.08).round();
            let inner = Rectangle {
                x: bounds.x + inset,
                y: bounds.y + inset,
                width: (bounds.width - inset * 2.0).max(1.0),
                height: (bounds.height - inset * 2.0).max(1.0),
            };
            let picture = image::Image::new(overlay.clone()).filter_method(image::FilterMethod::Linear).snap(true);
            renderer.draw_image(picture, inner, clip);
        }

        if self.disabled && (self.underlay.is_none() || self.dither.is_none()) {
            renderer.fill_quad(
                renderer::Quad { bounds, ..renderer::Quad::default() },
                Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.45)),
            );
        }

        if !self.count_label.is_empty() {
            let text = iced_core::Text {
                content: self.count_label.clone(),
                bounds: Size::new((bounds.width - 4.0).max(1.0), bounds.height),
                size: Pixels(self.text_size),
                line_height: text::LineHeight::default(),
                font: self.font,
                align_x: text::Alignment::Left,
                align_y: alignment::Vertical::Top,
                shaping: text::Shaping::Advanced,
                wrapping: text::Wrapping::None,
            };
            let pos = Point::new(bounds.x + 3.0, bounds.y + 1.0);
            if let Some(sh) = self.text_shadow {
                renderer.fill_text(text.clone(), Point::new(pos.x + sh, pos.y + sh), Color::BLACK, clip);
            }
            renderer.fill_text(text, pos, Color::WHITE, clip);
        }

        if !self.label.is_empty() {
            let tx = match self.align_x {
                text::Alignment::Left => bounds.x + 3.0,
                text::Alignment::Right => bounds.x + bounds.width - 3.0,
                _ => bounds.center_x(),
            };
            let color = if self.disabled {
                Color::from_rgba(self.text_color.r, self.text_color.g, self.text_color.b, 0.5)
            } else {
                self.text_color
            };
            let text = iced_core::Text {
                content: self.label.clone(),
                bounds: Size::new((bounds.width - 4.0).max(1.0), bounds.height),
                size: Pixels(self.text_size),
                line_height: text::LineHeight::default(),
                font: self.font,
                align_x: self.align_x,
                align_y: alignment::Vertical::Center,
                shaping: text::Shaping::Advanced,
                wrapping: text::Wrapping::None,
            };
            let pos = Point::new(tx, bounds.center_y());
            if let Some(sh) = self.text_shadow {
                let shade = if color.r + color.g + color.b > 0.1 { Color::BLACK } else { Color::WHITE };
                renderer.fill_text(text.clone(), Point::new(pos.x + sh, pos.y + sh), shade, clip);
            }
            renderer.fill_text(text, pos, color, clip);
        }
    }
}

impl<'a, M: Clone + 'a, R: crate::UiRenderer + 'a> From<SpriteButton<'a, M>> for Element<'a, M, iced_core::Theme, R> {
    fn from(w: SpriteButton<'a, M>) -> Self {
        Element::new(w)
    }
}
